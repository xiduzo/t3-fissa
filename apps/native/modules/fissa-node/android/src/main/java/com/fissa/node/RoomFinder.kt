package com.fissa.node

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Handler
import android.os.Looper
import java.net.Inet4Address

/**
 * Announces this device's node on the local network and finds the others,
 * through Android's own service discovery.
 *
 * p2panda announces itself with multicast from its own socket. A phone only
 * hears that while an app holds a multicast lock, and an iPhone cannot send
 * it at all. The system's discovery works on both, so every Fissa announces
 * the same service and tells its node where the others are.
 *
 * Everything inside runs on the main thread. The system calls listeners back
 * on a thread of its own, so each of them posts to the main one first.
 */
class RoomFinder(
  context: Context,
  /** Gets a device's node id and an `ip:port` it listens on. */
  private val found: (id: String, address: String) -> Unit
) {
  private val nsd = context.applicationContext.getSystemService(Context.NSD_SERVICE) as NsdManager
  private val main = Handler(Looper.getMainLooper())

  private var mine: Pair<String, Int>? = null
  private var advert: NsdManager.RegistrationListener? = null
  private var browse: NsdManager.DiscoveryListener? = null

  // Before Android 14 the system resolves one service at a time.
  private val waiting = ArrayDeque<NsdServiceInfo>()
  private var resolving = false

  /** Starts announcing `id` on `port` and looking for others. */
  fun start(id: String, port: Int) = onMain {
    if (mine != id to port || browse == null) {
      close()
      mine = id to port
      open()
    }
  }

  /** Stops both until the next `start`. */
  fun stop() = onMain {
    close()
    mine = null
  }

  /** The app left the screen and no party keeps it going: an advert for a device that cannot answer is worse than none. */
  fun pause() = onMain { close() }

  /** The app is back, or the service keeps it going: announce and look again. */
  fun resume() = onMain {
    if (mine != null && browse == null) open()
  }

  private fun onMain(work: () -> Unit) {
    main.post(work)
  }

  private fun open() {
    val (id, port) = mine ?: return
    val info = NsdServiceInfo().apply {
      // The name only has to be unique in the room; the system renames a clash.
      serviceName = id.take(NAME_LENGTH)
      serviceType = SERVICE
      setPort(port)
      setAttribute("id", id)
    }
    val registered = object : NsdManager.RegistrationListener {
      override fun onServiceRegistered(info: NsdServiceInfo) = Unit
      override fun onRegistrationFailed(info: NsdServiceInfo, error: Int) = Unit
      override fun onServiceUnregistered(info: NsdServiceInfo) = Unit
      override fun onUnregistrationFailed(info: NsdServiceInfo, error: Int) = Unit
    }
    val discovered = object : NsdManager.DiscoveryListener {
      override fun onDiscoveryStarted(type: String) = Unit
      override fun onDiscoveryStopped(type: String) = Unit
      override fun onStartDiscoveryFailed(type: String, error: Int) = Unit
      override fun onStopDiscoveryFailed(type: String, error: Int) = Unit
      override fun onServiceLost(info: NsdServiceInfo) = Unit
      override fun onServiceFound(info: NsdServiceInfo) = onMain {
        // A listener that was closed can still be called once more.
        if (browse === this) {
          waiting.addLast(info)
          resolveNext()
        }
      }
    }
    try {
      nsd.registerService(info, NsdManager.PROTOCOL_DNS_SD, registered)
      advert = registered
      nsd.discoverServices(SERVICE, NsdManager.PROTOCOL_DNS_SD, discovered)
      browse = discovered
    } catch (_: RuntimeException) {
      // The system has no room for another listener. The room stays unfound
      // until the next start; an invite's own address still works.
    }
  }

  private fun close() {
    advert?.let { runCatching { nsd.unregisterService(it) } }
    advert = null
    browse?.let { runCatching { nsd.stopServiceDiscovery(it) } }
    browse = null
    waiting.clear()
  }

  private fun resolveNext() {
    if (resolving) return
    val next = waiting.removeFirstOrNull() ?: return
    resolving = true
    val resolved = object : NsdManager.ResolveListener {
      override fun onResolveFailed(info: NsdServiceInfo, error: Int) = onMain { finish() }
      override fun onServiceResolved(info: NsdServiceInfo) = onMain {
        tell(info)
        finish()
      }
    }
    try {
      @Suppress("DEPRECATION")
      nsd.resolveService(next, resolved)
    } catch (_: RuntimeException) {
      finish()
    }
  }

  private fun finish() {
    resolving = false
    resolveNext()
  }

  private fun tell(info: NsdServiceInfo) {
    val id = info.attributes["id"]?.toString(Charsets.UTF_8) ?: return
    if (id == mine?.first || !NODE_ID.matches(id)) return
    @Suppress("DEPRECATION")
    val host = info.host as? Inet4Address ?: return
    found(id, "${host.hostAddress}:${info.port}")
  }

  companion object {
    /** The service every Fissa announces. Also in `app.json` and RoomFinder.swift. */
    const val SERVICE = "_fissa._udp"
    private const val NAME_LENGTH = 16

    /** A node id is a public key: 64 hex digits. Anything else is not passed on. */
    private val NODE_ID = Regex("^[0-9a-fA-F]{64}$")
  }
}
