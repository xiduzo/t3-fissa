package com.fissa.node

import android.Manifest
import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattServer
import android.bluetooth.BluetoothGattServerCallback
import android.bluetooth.BluetoothGattService
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.BluetoothServerSocket
import android.bluetooth.BluetoothSocket
import android.bluetooth.le.AdvertiseCallback
import android.bluetooth.le.AdvertiseData
import android.bluetooth.le.AdvertiseSettings
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.os.Build
import android.os.ParcelUuid
import android.os.SystemClock
import android.util.Log
import java.io.IOException
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import org.json.JSONException
import org.json.JSONObject

/**
 * The phone's Bluetooth, doing what the node says (ADR-0010).
 *
 * The node asks in commands, fetched by one thread that waits in
 * `nativeRadioNext`. What came of it goes back through `nativeCall` as the
 * operation `radio`. This class decides nothing: which phone to connect to
 * and which link to keep are the node's (`crates/fissa-node/src/app/radio.rs`).
 *
 * A phone is both sides at once. As a peripheral it announces the tag in a
 * service UUID and listens on an L2CAP channel, whose PSM another phone
 * reads from a characteristic. As a central it looks for tags of its party,
 * reads that PSM and opens the channel. An iPhone does the same in
 * Radio.swift.
 *
 * There is one radio for the app, like there is one node. Nothing of
 * Bluetooth is touched before the node first asks for it, so the owner is
 * asked for permission when a party needs it and not at launch.
 *
 * Everything inside runs on one thread, `work`. The system calls back on
 * threads of its own, so each callback posts to that one first. The threads
 * that wait (for a command, for a connection, for bytes) only wait.
 */
// Every call into Bluetooth is made after `usable()` said yes: the phone
// has L2CAP channels (Android 10) and the owner allowed Bluetooth. A
// permission that is taken away in between is caught where `work` runs.
@SuppressLint("MissingPermission", "NewApi")
internal class Radio private constructor(private val context: Context, private val door: Door) {
  /** The four ways through the door that the radio uses. */
  interface Door {
    /** Tells the node what happened: the operation `radio`. */
    fun tell(event: String)

    /** The next thing the node asks, or null. Waits. */
    fun asked(timeoutMs: Int): String?

    /** Hands the node bytes that arrived. Waits while the node is behind. -1: close. */
    fun received(link: Long, bytes: ByteArray, length: Int): Int

    /** Fetches bytes to send. Waits. 0: none yet. -1: close. */
    fun next(link: Long, into: ByteArray, timeoutMs: Int): Int
  }

  /**
   * Asks the owner for permissions, and answers whether all were given. Set
   * by the module, which knows the screen. Null: there is nobody to ask.
   */
  @Volatile var asker: ((permissions: Array<String>, answer: (Boolean) -> Unit) -> Unit)? = null

  private val work = Executors.newSingleThreadScheduledExecutor { Thread(it, "fissa-radio") }

  /** Tells the node what happened, one event after the other. */
  private val telling = Executors.newSingleThreadExecutor { Thread(it, "fissa-radio-events") }

  private val listens = AtomicBoolean()

  private val adapter: BluetoothAdapter? =
    (context.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager)?.adapter

  /** L2CAP channels over Bluetooth LE came with Android 10. */
  private val supported =
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q &&
      adapter != null &&
      context.packageManager.hasSystemFeature(PackageManager.FEATURE_BLUETOOTH_LE)

  /** The owner was asked, or did not need to be. */
  private var woke = false
  private var asking = false
  private var askedWhere = false

  /** What the node was last told about the radio. */
  private var told: Boolean? = null

  /** The app is off the screen, and no service keeps it going. */
  private var paused = false

  /** The tag the node wants announced. */
  private var tag: String? = null

  /** The party the node wants looked for: how a tag of it starts. */
  private var party: String? = null

  private var listening: BluetoothServerSocket? = null
  @Volatile private var psm = 0
  @Volatile private var server: BluetoothGattServer? = null
  private var advertising: AdvertiseCallback? = null
  private var announced: String? = null

  private var scanning: ScanCallback? = null
  private var looking: String? = null
  private var again: ScheduledFuture<*>? = null
  private var watch: ScheduledFuture<*>? = null

  private class Seen(val phone: BluetoothDevice, val at: Long, val told: Long)

  /** The phones that were seen, by the address the node knows them under. */
  private val seen = HashMap<String, Seen>()

  /** The connections that are being opened. */
  private val dials = HashMap<String, Dial>()
  private val open = HashMap<Long, Connection>()

  /** The number of the last connection. The node knows a link by it. */
  private var last = 0L

  private val power = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      onWork { settle() }
    }
  }

  // What the module calls.

  /** The node runs: start fetching what it asks. Safe to call again. */
  fun listen() {
    if (listens.compareAndSet(false, true)) {
      Thread(::fetch, "fissa-radio-asks").start()
      if (supported) {
        val turned = IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
          context.registerReceiver(power, turned, Context.RECEIVER_NOT_EXPORTED)
        } else {
          context.registerReceiver(power, turned)
        }
      }
    }
    // The node only asks once it heard that it may. Nothing was touched
    // yet, so this says what is known without asking the owner.
    onWork {
      told = null
      settle()
    }
  }

  /**
   * The app left the screen and no party keeps it going. A phone that sleeps answers nobody, and a
   * connection that nobody reads is worse than none: the node is told the
   * radio is gone.
   */
  fun pause() = onWork {
    paused = true
    settle()
  }

  /** The app is back, or the service keeps it going. */
  fun resume() = onWork {
    paused = false
    settle()
  }

  // What the node asks.

  private fun fetch() {
    while (true) {
      val since = SystemClock.elapsedRealtime()
      val asked = try {
        door.asked(WAIT_MS)
      } catch (gone: UnsatisfiedLinkError) {
        // A library without the radio's functions. There is no radio then.
        Log.w(LOG, "the node has no radio", gone)
        return
      }
      if (asked == null) {
        // Null at once means the node does not run: then the call does not wait.
        if (SystemClock.elapsedRealtime() - since < WAIT_MS / 2) Thread.sleep(1000)
        continue
      }
      val command = try {
        JSONObject(asked)
      } catch (_: JSONException) {
        continue
      }
      onWork { obey(command) }
    }
  }

  private fun obey(command: JSONObject) {
    when (command.optString("do")) {
      "advertise" -> {
        tag = command.optString("tag").takeIf { HEX.matches(it) && it.length == TAG_DIGITS } ?: return
        work()
      }
      "scan" -> {
        party = command.optString("party").takeIf { HEX.matches(it) && it.length == PARTY_DIGITS } ?: return
        work()
      }
      "quiet" -> {
        tag = null
        party = null
        hush()
      }
      "open" -> dial(command.optString("device"))
    }
  }

  // Whether there is a radio.

  private fun has(permission: String) =
    context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

  /** From Android 12 the owner allows Bluetooth by name. Before, the app has it by its manifest. */
  private fun allowed() =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.S || NEARBY.all { has(it) }

  /**
   * Whether the radio can be used. Before the node first asked, it is
   * whether Bluetooth is on: the owner was not asked yet.
   */
  private fun usable(): Boolean {
    if (paused || !supported || adapter?.isEnabled != true) return false
    return !woke || allowed()
  }

  /** Tells the node when the radio came or went, and acts on it. */
  private fun settle() {
    val usable = usable()
    if (!usable) {
      // The node asks again when the radio is back.
      tag = null
      party = null
      hush()
    }
    if (told != usable) {
      told = usable
      Log.i(LOG, "radio ${if (usable) "on" else "off"}")
      tell(JSONObject().put("event", "state").put("on", usable))
    }
    if (usable) work()
  }

  /** Does what the node last asked, as far as the radio is ready for it. */
  private fun work() {
    if (tag == null && party == null) return
    if (!woke) {
      ask()
      return
    }
    if (!usable()) return
    announce()
    look()
  }

  /** Asks the owner for Bluetooth, once for as long as the app runs. */
  private fun ask() {
    if (asking) return
    if (allowed()) {
      woke = true
      settle()
      return
    }
    asking = true
    val answered = { _: Boolean ->
      onWork {
        asking = false
        woke = true
        // Refused: the node hears that there is no radio, and asks nothing.
        settle()
      }
    }
    asker?.invoke(NEARBY, answered) ?: answered(false)
  }

  /** Stops announcing and looking, and closes every connection. */
  private fun hush() {
    again?.cancel(false)
    again = null
    scanning?.let { was -> quietly { adapter?.bluetoothLeScanner?.stopScan(was) } }
    scanning = null
    looking = null
    advertising?.let { was -> quietly { adapter?.bluetoothLeAdvertiser?.stopAdvertising(was) } }
    advertising = null
    announced = null
    psm = 0
    // Closing it ends the thread that waits for connections.
    listening?.let { was -> quietly { was.close() } }
    listening = null
    server?.let { was ->
      quietly {
        was.clearServices()
        was.close()
      }
    }
    server = null
    dials.values.toList().forEach { failed(it) }
    // Each one reports itself closed.
    open.values.toList().forEach { it.close() }
    seen.clear()
  }

  // Announcing.

  private fun announce() {
    val tag = tag ?: return
    val adapter = adapter ?: return
    if (listening == null) {
      val listening = try {
        adapter.listenUsingInsecureL2capChannel()
      } catch (refused: IOException) {
        Log.w(LOG, "no channel", refused)
        return
      }
      this.listening = listening
      psm = listening.psm
      Thread({ answer(listening) }, "fissa-radio-answers").start()
    }
    if (server == null) {
      val manager = context.getSystemService(Context.BLUETOOTH_SERVICE) as BluetoothManager
      val server = manager.openGattServer(context, serving) ?: return
      val says = BluetoothGattCharacteristic(
        PSM, BluetoothGattCharacteristic.PROPERTY_READ, BluetoothGattCharacteristic.PERMISSION_READ)
      val service = BluetoothGattService(SERVICE, BluetoothGattService.SERVICE_TYPE_PRIMARY)
      service.addCharacteristic(says)
      server.addService(service)
      this.server = server
    }
    if (announced == tag) return
    val advertiser = adapter.bluetoothLeAdvertiser ?: return
    advertising?.let { was -> quietly { advertiser.stopAdvertising(was) } }
    val settings = AdvertiseSettings.Builder()
      .setAdvertiseMode(AdvertiseSettings.ADVERTISE_MODE_BALANCED)
      .setTxPowerLevel(AdvertiseSettings.ADVERTISE_TX_POWER_MEDIUM)
      .setConnectable(true)
      .setTimeout(0)
      .build()
    // Only the UUID. With the phone's name beside it the packet is too long.
    val data = AdvertiseData.Builder()
      .setIncludeDeviceName(false)
      .setIncludeTxPowerLevel(false)
      .addServiceUuid(ParcelUuid(uuidOf(tag)))
      .build()
    val started = object : AdvertiseCallback() {
      override fun onStartFailure(errorCode: Int) = onWork {
        Log.w(LOG, "not announcing: $errorCode")
        if (advertising === this) {
          advertising = null
          announced = null
        }
      }
    }
    advertiser.startAdvertising(settings, data, started)
    advertising = started
    announced = tag
    Log.i(LOG, "announcing $tag, psm $psm")
  }

  /** Answers the one question another phone asks before it connects: which PSM. */
  private val serving = object : BluetoothGattServerCallback() {
    override fun onCharacteristicReadRequest(
      device: BluetoothDevice,
      requestId: Int,
      offset: Int,
      characteristic: BluetoothGattCharacteristic
    ) {
      val server = server ?: return
      val psm = psm
      // Two bytes, the low one first, as CoreBluetooth reads it.
      val value = byteArrayOf(psm.toByte(), (psm shr 8).toByte())
      quietly {
        if (characteristic.uuid != PSM || psm <= 0 || offset > value.size) {
          server.sendResponse(device, requestId, BluetoothGatt.GATT_FAILURE, 0, null)
        } else {
          server.sendResponse(
            device, requestId, BluetoothGatt.GATT_SUCCESS, offset,
            value.copyOfRange(offset, value.size))
        }
      }
    }
  }

  /** Waits for the connections other phones open, until the channel is closed. */
  private fun answer(listening: BluetoothServerSocket) {
    while (true) {
      val socket = try {
        listening.accept()
      } catch (_: IOException) {
        return
      }
      onWork {
        if (this.listening === listening) {
          adopt(socket, socket.remoteDevice.address, null)
        } else {
          quietly { socket.close() }
        }
      }
    }
  }

  // Looking.

  private fun look() {
    val party = party ?: return
    if (looking == party) return
    // Before Android 12 a search needs the permission for the phone's place.
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S && !has(Manifest.permission.ACCESS_FINE_LOCATION)) {
      if (!askedWhere) {
        askedWhere = true
        asker?.invoke(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION)) { onWork { look() } }
      }
      return
    }
    val scanner = adapter?.bluetoothLeScanner ?: return
    scanning?.let { was -> quietly { scanner.stopScan(was) } }
    // Every tag of the party: the UUID's first 96 bits, whoever the member is.
    val filter = ScanFilter.Builder()
      .setServiceUuid(ParcelUuid(uuidOf(party + "0".repeat(TAG_DIGITS - PARTY_DIGITS))), ParcelUuid(PARTY_MASK))
      .build()
    val settings = ScanSettings.Builder()
      .setScanMode(ScanSettings.SCAN_MODE_BALANCED)
      .setCallbackType(ScanSettings.CALLBACK_TYPE_ALL_MATCHES)
      .build()
    val found = object : ScanCallback() {
      override fun onScanResult(callbackType: Int, result: ScanResult) = onWork {
        if (scanning === this) saw(result)
      }

      override fun onScanFailed(errorCode: Int) = onWork {
        Log.w(LOG, "not looking: $errorCode")
        if (scanning === this) {
          scanning = null
          looking = null
        }
      }
    }
    scanner.startScan(listOf(filter), settings, found)
    scanning = found
    looking = party
    Log.i(LOG, "looking for party $party")
    // Android turns a search that runs for half an hour into one that only
    // listens along with others. Starting it again keeps it a search.
    again?.cancel(false)
    again = work.schedule({ onWork { lookAgain() } }, LOOKS_AGAIN_MINUTES, TimeUnit.MINUTES)
  }

  private fun lookAgain() {
    if (looking == null) return
    looking = null
    work()
  }

  private fun saw(result: ScanResult) {
    val party = party ?: return
    val tag = result.scanRecord?.serviceUuids?.firstNotNullOfOrNull { tagOf(it.uuid) } ?: return
    // The filter is the system's, and some phones apply it loosely.
    if (!tag.startsWith(party)) return
    val address = result.device.address
    val now = SystemClock.elapsedRealtime()
    val before = seen[address]
    // The system reports every packet. The node hears of a phone every few seconds.
    val tells = before == null || now - before.told >= TELLS_EVERY_MS
    seen[address] = Seen(result.device, now, if (tells) now else before!!.told)
    if (seen.size > REMEMBERS) {
      seen.entries.removeAll { now - it.value.at > REMEMBERS_MS }
    }
    if (tells) {
      if (before == null) Log.i(LOG, "saw $tag")
      tell(JSONObject().put("event", "seen").put("device", address).put("tag", tag))
    }
  }

  // Connecting.

  /** One connection that is being opened: find the PSM, then open the channel. */
  private inner class Dial(val address: String, val phone: BluetoothDevice) : BluetoothGattCallback() {
    var gatt: BluetoothGatt? = null
    var giveUp: ScheduledFuture<*>? = null
    @Volatile var socket: BluetoothSocket? = null

    /** The connection the dial became. From then on it only watches for its end. */
    var became: Connection? = null

    override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) = onWork {
      if (newState == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS) {
        if (dials[address] !== this || !gatt.discoverServices()) failed(this)
      } else {
        failed(this)
        // The channel went with the connection.
        became?.close()
      }
    }

    override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) = onWork {
      if (dials[address] !== this) return@onWork
      val says = gatt.getService(SERVICE)?.getCharacteristic(PSM)
      if (status != BluetoothGatt.GATT_SUCCESS || says == null || !gatt.readCharacteristic(says)) {
        failed(this)
      }
    }

    // Before Android 13 the value is on the characteristic.
    @Deprecated("Android 13 calls the one below")
    @Suppress("DEPRECATION")
    override fun onCharacteristicRead(
      gatt: BluetoothGatt,
      characteristic: BluetoothGattCharacteristic,
      status: Int
    ) {
      read(characteristic, characteristic.value, status)
    }

    override fun onCharacteristicRead(
      gatt: BluetoothGatt,
      characteristic: BluetoothGattCharacteristic,
      value: ByteArray,
      status: Int
    ) {
      read(characteristic, value, status)
    }

    private fun read(characteristic: BluetoothGattCharacteristic, value: ByteArray?, status: Int) = onWork {
      if (dials[address] !== this || characteristic.uuid != PSM) return@onWork
      val psm = if (status == BluetoothGatt.GATT_SUCCESS && value != null && value.size >= 2) {
        (value[0].toInt() and 0xff) or ((value[1].toInt() and 0xff) shl 8)
      } else {
        0
      }
      if (psm == 0) {
        failed(this)
        return@onWork
      }
      // Opening waits, so it has a thread of its own.
      Thread({ connect(psm) }, "fissa-radio-opens").start()
    }

    private fun connect(psm: Int) {
      val opened = try {
        val channel = phone.createInsecureL2capChannel(psm)
        // Kept before the wait, so that giving up can end it.
        socket = channel
        channel.connect()
        true
      } catch (_: IOException) {
        false
      } catch (_: RuntimeException) {
        // The PSM is what the other phone said. Android refuses some numbers.
        false
      }
      onWork {
        val channel = socket
        if (dials[address] !== this) {
          quietly { channel?.close() }
        } else if (!opened || channel == null) {
          failed(this)
        } else {
          dials.remove(address)
          giveUp?.cancel(false)
          became = adopt(channel, address, this)
        }
      }
    }
  }

  private fun dial(address: String) {
    if (dials.containsKey(address)) return
    // The phone as the search found it: an address alone does not say that
    // it is a Bluetooth LE address, nor of which kind.
    val phone = seen[address]?.phone
    if (phone == null || !woke || !usable()) {
      tell(JSONObject().put("event", "failed").put("device", address))
      return
    }
    val dial = Dial(address, phone)
    dials[address] = dial
    dial.giveUp = work.schedule({ onWork { failed(dial) } }, OPENS_WITHIN_SECONDS, TimeUnit.SECONDS)
    // The call that replaces this one came with API level 37. This one works from Android 10.
    @Suppress("DEPRECATION")
    dial.gatt = phone.connectGatt(context, false, dial, BluetoothDevice.TRANSPORT_LE)
    Log.i(LOG, "opening to $address")
  }

  /** A connection that was asked for did not open. */
  private fun failed(dial: Dial) {
    if (dials[dial.address] !== dial) return
    dials.remove(dial.address)
    dial.giveUp?.cancel(false)
    quietly { dial.socket?.close() }
    hangUp(dial)
    Log.i(LOG, "could not open to ${dial.address}")
    tell(JSONObject().put("event", "failed").put("device", dial.address))
  }

  private fun hangUp(dial: Dial) {
    val gatt = dial.gatt ?: return
    dial.gatt = null
    quietly {
      gatt.disconnect()
      gatt.close()
    }
  }

  /** A channel is open, either way round: it gets a number and its threads. */
  private fun adopt(socket: BluetoothSocket, address: String, dial: Dial?): Connection? {
    if (open.size >= MOST || !usable()) {
      quietly { socket.close() }
      if (dial != null) {
        hangUp(dial)
        tell(JSONObject().put("event", "failed").put("device", address))
      }
      return null
    }
    last += 1
    val connection = Connection(last, socket, dial)
    open[connection.link] = connection
    Log.i(LOG, "link ${connection.link} opened, ${if (dial == null) "answered" else "dialed"}")
    val opened = JSONObject()
      .put("event", "opened")
      .put("link", connection.link)
      .put("device", address)
      .put("dialed", dial != null)
    // The node hears of the link before a byte of it moves: a number it
    // does not know means "close the connection".
    telling.execute {
      say(opened)
      connection.start()
    }
    if (watch == null) {
      watch = work.scheduleWithFixedDelay({ onWork { check() } }, WATCH_SECONDS, WATCH_SECONDS, TimeUnit.SECONDS)
    }
    return connection
  }

  /** A connection is over. */
  private fun ended(connection: Connection) {
    if (open.remove(connection.link) == null) return
    connection.dial?.let { hangUp(it) }
    Log.i(LOG, "link ${connection.link} closed: ${connection.heard} bytes in, ${connection.said} out")
    tell(JSONObject().put("event", "closed").put("link", connection.link))
    if (open.isEmpty()) {
      watch?.cancel(false)
      watch = null
    }
  }

  /**
   * Every ten seconds while a connection is open: says what each carried,
   * and gives up one whose other end takes nothing.
   */
  private fun check() {
    val now = SystemClock.elapsedRealtime()
    for (connection in open.values.toList()) {
      val carried = connection.heard to connection.said
      if (carried != connection.shown) {
        connection.shown = carried
        Log.i(LOG, "link ${connection.link}: ${carried.first} bytes in, ${carried.second} out")
      }
      val since = connection.writingSince
      if (since != 0L && now - since > STUCK_AFTER_MS) {
        Log.i(LOG, "link ${connection.link} takes no bytes")
        connection.close()
      }
    }
  }

  /**
   * One connection: an L2CAP channel, and the two threads that carry its
   * bytes to and from the node.
   *
   * One thread reads, and hands what it reads to the node. That call waits
   * while the node is behind: then this thread reads nothing, the channel
   * fills, and the other phone stops sending. The other thread waits for
   * bytes from the node and writes them. They never wait for each other.
   */
  private inner class Connection(val link: Long, val socket: BluetoothSocket, val dial: Dial?) {
    private val closed = AtomicBoolean()
    @Volatile var heard = 0L
    @Volatile var said = 0L
    @Volatile var writingSince = 0L
    var shown = 0L to 0L

    fun start() {
      Thread(::read, "fissa-link-$link-in").start()
      Thread(::write, "fissa-link-$link-out").start()
    }

    /** Ends the connection, from any thread. Closing the socket ends both waits. */
    fun close() {
      if (!closed.compareAndSet(false, true)) return
      quietly { socket.close() }
      onWork { ended(this) }
    }

    private fun read() {
      val bytes = ByteArray(PIECE)
      try {
        val input = socket.inputStream
        while (!closed.get()) {
          val count = input.read(bytes)
          if (count < 0) break
          if (count == 0) continue
          heard += count
          // Waits for as long as the node is behind.
          if (door.received(link, bytes, count) != 0) break
        }
      } catch (_: IOException) {
        // The connection is gone.
      } catch (odd: RuntimeException) {
        Log.w(LOG, "link $link broke", odd)
      }
      close()
    }

    private fun write() {
      val bytes = ByteArray(PIECE)
      try {
        val output = socket.outputStream
        while (!closed.get()) {
          val count = door.next(link, bytes, LINK_WAIT_MS)
          if (count < 0) break // The node ended the link.
          if (count == 0) continue
          writingSince = SystemClock.elapsedRealtime()
          // Waits until the channel took all of it.
          output.write(bytes, 0, count)
          writingSince = 0
          said += count
        }
      } catch (_: IOException) {
        // The connection is gone.
      } catch (odd: RuntimeException) {
        Log.w(LOG, "link $link broke", odd)
      }
      close()
    }
  }

  // Telling the node.

  private fun tell(event: JSONObject) {
    telling.execute { say(event) }
  }

  private fun say(event: JSONObject) {
    try {
      door.tell(event.toString())
    } catch (gone: UnsatisfiedLinkError) {
      Log.w(LOG, "the node has no radio", gone)
    }
  }

  /**
   * Runs on the radio's one thread. Bluetooth throws when a permission was
   * taken away or the radio went off in the middle of something. That ends
   * the step, not the app: the phone's state says the rest.
   */
  private fun onWork(step: () -> Unit) {
    work.execute {
      try {
        step()
      } catch (refused: RuntimeException) {
        Log.w(LOG, "the radio refused", refused)
      }
    }
  }

  /** For closing and stopping, where a refusal changes nothing. */
  private inline fun quietly(step: () -> Unit) {
    try {
      step()
    } catch (_: IOException) {
    } catch (_: RuntimeException) {
    }
  }

  companion object {
    /** `adb logcat -s FissaRadio` shows what the radio does. */
    private const val LOG = "FissaRadio"

    /**
     * The first 32 bits of the service UUID a phone announces. The other 96
     * are the tag. An iPhone can announce only a name and service UUIDs, and
     * the name has no room for a tag. Also in Radio.swift.
     */
    private const val ANNOUNCES = "f155a001"

    /** The service that holds the PSM. Also in Radio.swift. */
    private val SERVICE: UUID = UUID.fromString("f155a000-0d18-4f89-a2b6-50641cfdef33")

    /** Apple's own characteristic for the PSM of an L2CAP channel. */
    private val PSM: UUID = UUID.fromString("abdd3056-28fa-441d-a470-55a75a52553a")

    /** A tag is 24 hex digits. The first 16 name the party. */
    private const val TAG_DIGITS = 24
    private const val PARTY_DIGITS = 16
    private val HEX = Regex("^[0-9a-f]+$")

    /** The bits of a service UUID that every member of a party announces. */
    private val PARTY_MASK = UUID(-1L, -1L shl 32)

    /** From Android 12 the owner allows these three as "nearby devices". */
    private val NEARBY = arrayOf(
      Manifest.permission.BLUETOOTH_SCAN,
      Manifest.permission.BLUETOOTH_ADVERTISE,
      Manifest.permission.BLUETOOTH_CONNECT)

    private const val WAIT_MS = 5000
    private const val LINK_WAIT_MS = 1000

    /** How many bytes cross the door in one call. */
    private const val PIECE = 4096

    /** The node asks again after 30 seconds, so this gives up before that. */
    private const val OPENS_WITHIN_SECONDS = 20L
    private const val LOOKS_AGAIN_MINUTES = 15L
    private const val TELLS_EVERY_MS = 5000L
    private const val REMEMBERS = 64
    private const val REMEMBERS_MS = 120_000L

    /**
     * The most connections at once. The node keeps four links, and closes
     * what is over that itself. This only stops a stranger from opening
     * more than the phone has threads for.
     */
    private const val MOST = 8
    private const val WATCH_SECONDS = 10L

    /**
     * How long the other phone may take no bytes before the connection is
     * given up. The node ends such a link after 30 seconds, but a thread
     * that waits in a write does not hear of it.
     */
    private const val STUCK_AFTER_MS = 60_000L

    @Volatile private var shared: Radio? = null

    /** The app's one radio. The first caller's door is the one it keeps. */
    fun shared(context: Context, door: Door): Radio =
      shared ?: synchronized(this) {
        shared ?: Radio(context.applicationContext, door).also { shared = it }
      }

    /** The app's radio, if the node ever ran. */
    fun running(): Radio? = shared

    /** The service UUID that announces a tag. */
    private fun uuidOf(tag: String): UUID = UUID.fromString(
      "$ANNOUNCES-${tag.substring(0, 4)}-${tag.substring(4, 8)}-${tag.substring(8, 12)}-${tag.substring(12)}")

    /** The tag a service UUID announces, if it is one of ours. */
    private fun tagOf(uuid: UUID): String? {
      val digits = uuid.toString().replace("-", "")
      return digits.takeIf { it.startsWith(ANNOUNCES) }?.substring(ANNOUNCES.length)
    }
  }
}
