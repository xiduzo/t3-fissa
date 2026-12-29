package com.fissa.node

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
 * The package, the class name and the two native methods are named in
 * crates/fissa-mobile/src/android.rs. Renaming one side only fails at the
 * first call, and R8 must keep these names in a release build.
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

  override fun definition() = ModuleDefinition {
    Name("FissaNode")

    Function("abiVersion") { nativeAbiVersion() }

    // For reads that answer at once: `version`, `view`.
    Function("callSync") { op: String, request: String? -> nativeCall(op, request) }

    AsyncFunction("call") Coroutine { op: String, request: String? ->
      withContext(Dispatchers.IO) { nativeCall(op, request) }
    }

    // Announces the node on the local network and finds the others in the
    // room. `id` is the node's own id, `port` where it listens.
    Function("findRoom") { id: String, port: Int -> finder()?.start(id, port) }

    Function("leaveRoom") { finder?.stop() }

    OnActivityEntersBackground { finder?.pause() }

    OnActivityEntersForeground { finder?.resume() }

    OnDestroy { finder?.stop() }
  }

  private external fun nativeCall(op: String, request: String?): String

  private external fun nativeAbiVersion(): Int

  companion object {
    init {
      System.loadLibrary("fissa_mobile")
    }
  }
}
