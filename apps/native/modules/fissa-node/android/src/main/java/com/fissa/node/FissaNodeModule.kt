package com.fissa.node

import expo.modules.kotlin.functions.Coroutine
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The app's door to the Fissa node. Every call is an operation name and a
 * JSON request, answered with JSON. See crates/fissa-mobile.
 *
 * The package, the class name and the two native methods are named in
 * crates/fissa-mobile/src/android.rs. Renaming one side only fails at the
 * first call, and R8 must keep these names in a release build.
 */
class FissaNodeModule : Module() {
  override fun definition() = ModuleDefinition {
    Name("FissaNode")

    Function("abiVersion") { nativeAbiVersion() }

    // For reads that answer at once: `version`, `view`.
    Function("callSync") { op: String, request: String? -> nativeCall(op, request) }

    AsyncFunction("call") Coroutine { op: String, request: String? ->
      withContext(Dispatchers.IO) { nativeCall(op, request) }
    }
  }

  private external fun nativeCall(op: String, request: String?): String

  private external fun nativeAbiVersion(): Int

  companion object {
    init {
      System.loadLibrary("fissa_mobile")
    }
  }
}
