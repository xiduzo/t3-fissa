package com.fissa.node

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import expo.modules.interfaces.permissions.PermissionsStatus
import expo.modules.kotlin.functions.Coroutine
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import java.util.concurrent.Executors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/**
 * The app's door to the Fissa node. Every call is an operation name and a
 * JSON request, answered with JSON. See crates/fissa-mobile.
 *
 * The package, the class name and the six native methods are named in
 * crates/fissa-mobile/src/android.rs. Renaming one side only fails at the
 * first call. `consumer-rules.pro` makes R8 keep these names in a release
 * build.
 *
 * The native methods are static: the node outlives this object, and the
 * service calls it when no screen and no JavaScript is left.
 */
class FissaNodeModule : Module() {
  /** JavaScript listens to `view`. */
  @Volatile internal var watchesView = false
    private set

  private fun finder(): RoomFinder? {
    finder?.let { return it }
    val context = appContext.reactContext ?: return null
    return RoomFinder(context) { id, address ->
      val request = JSONObject().put("peer", id).put("addresses", JSONArray().put(address))
      telling.execute { nativeCall("know", request.toString()) }
    }.also { finder = it }
  }

  /** Hands JavaScript what the node said, if it is still there to hear it. */
  internal fun say(event: String, json: String) {
    try {
      sendEvent(event, mapOf("json" to json))
    } catch (gone: RuntimeException) {
      Log.w("FissaNode", "nobody heard $event", gone)
    }
  }

  /**
   * Asks whether the app may notify, when a party is there and the app is on
   * the screen. A no is an answer: from then on Android says that a new
   * question needs a reason, and we have none. Everything works without.
   */
  internal fun askToNotify() {
    if (askedToNotify || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
    val permission = Manifest.permission.POST_NOTIFICATIONS
    val activity = appContext.currentActivity ?: return
    val asks = appContext.permissions ?: return
    askedToNotify = true
    if (activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return
    if (activity.shouldShowRequestPermissionRationale(permission)) return
    asks.askForPermissions({ Party.mayNotify() }, permission)
  }

  /**
   * The phone's Bluetooth (ADR-0010). There is one for the app, and it
   * keeps the door of the module that made it. This module only says whom
   * to ask for permission.
   */
  private fun radio(): Radio? {
    val context = appContext.reactContext ?: return null
    val door = object : Radio.Door {
      override fun tell(event: String) {
        nativeCall("radio", event)
      }

      override fun asked(timeoutMs: Int) = nativeRadioNext(timeoutMs)

      override fun received(link: Long, bytes: ByteArray, length: Int) =
        nativeLinkReceived(link, bytes, length)

      override fun next(link: Long, into: ByteArray, timeoutMs: Int) =
        nativeLinkNext(link, into, timeoutMs)
    }
    return Radio.shared(context, door).also { radio ->
      radio.asker = { permissions, answer ->
        // The system's question needs the screen, and so the main thread.
        Handler(Looper.getMainLooper()).post {
          val asks = appContext.permissions
          if (asks == null) {
            answer(false)
          } else {
            asks.askForPermissions(
              { given -> answer(given.values.all { it.status == PermissionsStatus.GRANTED }) },
              *permissions)
          }
        }
      }
    }
  }

  override fun definition() = ModuleDefinition {
    Name("FissaNode")

    Events("view", "glance")

    OnCreate { Pump.attach(this@FissaNodeModule) }

    OnStartObserving("view") {
      watchesView = true
      Pump.listening()
    }

    OnStopObserving("view") { watchesView = false }

    OnStartObserving("glance") { Pump.sayGlance(this@FissaNodeModule) }

    Function("abiVersion") { nativeAbiVersion() }

    // For reads that answer at once: `view`, `keys`.
    Function("callSync") { op: String, request: String? -> nativeCall(op, request) }

    AsyncFunction("call") Coroutine { op: String, request: String? ->
      withContext(Dispatchers.IO) {
        val answer = nativeCall(op, request)
        // From here on the node runs, and may ask things of the radio.
        if (op == "start") {
          radio()?.listen()
          appContext.reactContext?.let { Pump.start(it) }
        }
        answer
      }
    }

    // Announces the node on the local network and finds the others in the
    // room. `id` is the node's own id, `port` where it listens.
    Function("findRoom") { id: String, port: Int -> finder()?.start(id, port) }

    Function("leaveRoom") { finder?.stop() }

    OnActivityEntersBackground { screen(false) }

    OnActivityEntersForeground { screen(true) }
  }

  private fun screen(on: Boolean) {
    Pump.screen(on)
    Party.screen(on)
  }

  companion object {
    init {
      System.loadLibrary("fissa_mobile")
    }

    /** Tells the node where the devices are that the finder hears of, off the main thread. */
    private val telling = Executors.newSingleThreadExecutor()

    /**
     * Made at the first `findRoom`, so a party that never starts makes none.
     * There is one for the app, like there is one node: it goes on when
     * JavaScript reloads or the activity is gone.
     */
    @Volatile internal var finder: RoomFinder? = null
      private set

    /** Once for as long as the app runs. A question that something else pushed away comes back at the next launch. */
    private var askedToNotify = false

    /** Runs an operation for the service, without JavaScript. */
    internal fun node(op: String, request: String?): String = nativeCall(op, request)

    /** Waits for news of `what` ("view" or "glance"). Null: nothing new yet. */
    internal fun next(what: String, waitMs: Int): String? = nativeNext(what, waitMs)

    @JvmStatic private external fun nativeCall(op: String, request: String?): String

    @JvmStatic private external fun nativeAbiVersion(): Int

    /** The newest view or glance as JSON, once there is one that was not given out yet. */
    @JvmStatic private external fun nativeNext(what: String, waitMs: Int): String?

    /** Hands the node bytes that arrived on a connection. 0, or -1: close it. */
    @JvmStatic private external fun nativeLinkReceived(connection: Long, bytes: ByteArray, length: Int): Int

    /** Fetches bytes to send on a connection. How many, 0 for none yet, or -1: close it. */
    @JvmStatic private external fun nativeLinkNext(connection: Long, into: ByteArray, timeoutMs: Int): Int

    /** The next thing the node asks of the radio, as JSON, or null. */
    @JvmStatic private external fun nativeRadioNext(timeoutMs: Int): String?
  }
}
