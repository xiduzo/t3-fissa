import ExpoModulesCore
import FissaMobileFFI

/// The app's door to the Fissa node. Every call is an operation name and a
/// JSON request, answered with JSON. See crates/fissa-mobile.
public class FissaNodeModule: Module {
  /// Calls that may wait on the network or the store. Without a queue of its
  /// own, an async function shares one serial queue with every Expo module.
  private static let calls = DispatchQueue(
    label: "com.fissa.node.calls", qos: .userInitiated, attributes: .concurrent)

  public func definition() -> ModuleDefinition {
    Name("FissaNode")

    Function("abiVersion") { () -> Int in
      Int(fissa_abi_version())
    }

    // For reads that answer at once: `version`, `view`.
    Function("callSync") { (op: String, request: String?) -> String in
      Self.answer(op, request)
    }

    AsyncFunction("call") { (op: String, request: String?, promise: Promise) in
      Self.calls.async {
        promise.resolve(Self.answer(op, request))
      }
    }
  }

  private static func answer(_ op: String, _ request: String?) -> String {
    let raw: UnsafeMutablePointer<CChar>? = op.withCString { op in
      guard let request else { return fissa_call(op, nil) }
      return request.withCString { fissa_call(op, $0) }
    }
    guard let raw else {
      return #"{"error":"Fissa ran out of memory","code":"out-of-memory"}"#
    }
    defer { fissa_string_free(raw) }
    return String(cString: raw)
  }
}
