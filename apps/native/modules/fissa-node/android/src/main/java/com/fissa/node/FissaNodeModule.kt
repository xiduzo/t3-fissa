package com.fissa.node

import android.os.Handler
import android.os.Looper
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
 * The package, the class name and the five native methods are named in
 * crates/fissa-mobile/src/android.rs. Renaming one side only fails at the
 * first call. `consumer-rules.pro` makes R8 keep these names in a release
 * build.
 */
class FissaNodeModule : Module() {
  /** Tells the node where the devices are that the finder hears of, off the main thread. */
  private val telling = Executors.newSingleThreadExecutor()

  /** Made at the first `findRoom`, so a party that never starts makes none. */
  private var finder: RoomFinder? = null

  private fun finder(): RoomFinder? {
    finder?.let { return it }
    val context = appContext.reactContext ?: return null
    return RoomFinder(context) { id, address ->
      val request = JSONObject().put("peer", id).put("addresses", JSONArray().put(address))
      telling.execute { nativeCall("know", request.toString()) }
    }.also { finder = it }
  }

  /**
   * The phone's Bluetooth (ADR-0010). There is one for the app, and it
   * keeps the door of the module that made it. This module only says whom
   * to ask for permission, and when the app leaves the screen.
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

    Function("abiVersion") { nativeAbiVersion() }

    // For reads that answer at once: `version`, `view`.
    Function("callSync") { op: String, request: String? -> nativeCall(op, request) }

    AsyncFunction("call") Coroutine { op: String, request: String? ->
      withContext(Dispatchers.IO) {
        val answer = nativeCall(op, request)
        // From here on the node runs, and may ask things of the radio.
        if (op == "start") radio()?.listen()
        answer
      }
    }

    // Announces the node on the local network and finds the others in the
    // room. `id` is the node's own id, `port` where it listens.
    Function("findRoom") { id: String, port: Int -> finder()?.start(id, port) }

    Function("leaveRoom") { finder?.stop() }

    OnActivityEntersBackground {
      finder?.pause()
      Radio.running()?.pause()
    }

    OnActivityEntersForeground {
      finder?.resume()
      Radio.running()?.resume()
    }

    OnDestroy { finder?.stop() }
  }

  private external fun nativeCall(op: String, request: String?): String

  private external fun nativeAbiVersion(): Int

  /** Hands the node bytes that arrived on a connection. 0, or -1: close it. */
  private external fun nativeLinkReceived(connection: Long, bytes: ByteArray, length: Int): Int

  /** Fetches bytes to send on a connection. How many, 0 for none yet, or -1: close it. */
  private external fun nativeLinkNext(connection: Long, into: ByteArray, timeoutMs: Int): Int

  /** The next thing the node asks of the radio, as JSON, or null. */
  private external fun nativeRadioNext(timeoutMs: Int): String?

  companion object {
    init {
      System.loadLibrary("fissa_mobile")
    }
  }
}
