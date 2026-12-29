import ExpoModulesCore
import FissaMobileFFI

/// The app's door to the Fissa node. Every call is an operation name and a
/// JSON request, answered with JSON. See crates/fissa-mobile.
public class FissaNodeModule: Module {
  /// Calls that may wait on the network or the store. Without a queue of its
  /// own, an async function shares one serial queue with every Expo module.
  private static let calls = DispatchQueue(
    label: "com.fissa.node.calls", qos: .userInitiated, attributes: .concurrent)

  /// Tells the node where the devices are that the finder hears of.
  private let finder = RoomFinder { id, address in
    let request: [String: Any] = ["peer": id, "addresses": [address]]
    guard let json = try? JSONSerialization.data(withJSONObject: request),
      let text = String(data: json, encoding: .utf8)
    else { return }
    FissaNodeModule.calls.async {
      _ = FissaNodeModule.answer("know", text)
    }
  }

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
        let answer = Self.answer(op, request)
        // From here on the node runs, and may ask things of the radio.
        if op == "start" {
          Radio.shared.listen()
        }
        promise.resolve(answer)
      }
    }

    // Announces the node on the local network and finds the others in the
    // room. `id` is the node's own id, `port` where it listens.
    Function("findRoom") { (id: String, port: Int) in
      guard let port = UInt16(exactly: port) else { return }
      self.finder.start(id: id, port: port)
    }

    Function("leaveRoom") {
      self.finder.stop()
    }

    OnAppEntersBackground {
      self.finder.pause()
      Radio.shared.pause()
    }

    OnAppEntersForeground {
      self.finder.resume()
      Radio.shared.resume()
    }

    // Also after the owner answered the question about Bluetooth: iOS
    // does not always say that the answer changed something.
    OnAppBecomesActive {
      Radio.shared.resume()
    }

    OnDestroy {
      self.finder.stop()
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
