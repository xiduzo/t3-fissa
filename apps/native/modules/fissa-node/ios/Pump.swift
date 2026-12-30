import FissaMobileFFI
import Foundation

/// Carries what the node has to say to JavaScript.
///
/// The node calls nothing (ADR-0003), so a thread asks: it sleeps in
/// `fissa_next` until there is something newer than what it got last. There
/// is one pump for each kind, started once and never ended. A reload of
/// JavaScript makes the module anew, and the pump then sends to the new one.
final class Pump {
  /// Everything a screen shows. Of no use while no screen is seen, so this
  /// one rests while the app is away or JavaScript does not listen.
  static let view = Pump("view", rests: true)

  /// The line for outside the app. It goes on in the background: the Live
  /// Activity and the reminder are for then.
  static let glance = Pump("glance", rests: false)

  private let what: String
  private let rests: Bool

  /// Guards everything below, and wakes the thread when it may go on.
  private let gate = NSCondition()
  private var started = false
  private var onScreen = true
  private weak var module: FissaNodeModule?
  /// The module that JavaScript listens to.
  private weak var heard: FissaNodeModule?
  /// Fetched, and not sent yet. The node gives each thing out once, so it
  /// is kept until somebody can take it.
  private var waiting: String?
  private var last: String?
  private var also: ((String) -> Void)?

  private init(_ what: String, rests: Bool) {
    self.what = what
    self.rests = rests
  }

  /// The node runs. `also` gets everything too, on the pump's own thread.
  func start(also: ((String) -> Void)? = nil) {
    gate.lock()
    let first = !started
    started = true
    if first { self.also = also }
    gate.unlock()
    guard first else { return }
    let thread = Thread { [self] in run() }
    thread.name = "fissa-\(what)"
    thread.start()
  }

  /// JavaScript started again, or for the first time.
  func use(_ module: FissaNodeModule) {
    change { self.module = module }
  }

  func listened(to module: FissaNodeModule) {
    change {
      guard self.module === module else { return }
      heard = module
      // Who listens late hears where things stand. Not for `view`: a screen
      // reads that itself, and what is kept here can be older.
      if !rests, waiting == nil { waiting = last }
    }
  }

  func ignored(by module: FissaNodeModule) {
    change { if heard === module { heard = nil } }
  }

  func screen(_ on: Bool) {
    change { onScreen = on }
  }

  private func change(_ make: () -> Void) {
    gate.lock()
    make()
    gate.broadcast()
    gate.unlock()
    if !rests { send() }
  }

  private func run() {
    while true {
      if rests {
        gate.lock()
        while !onScreen || heard == nil { gate.wait() }
        gate.unlock()
        send()
      }
      guard let raw = what.withCString({ fissa_next($0, 5000) }) else { continue }
      let text = String(cString: raw)
      fissa_string_free(raw)
      gate.lock()
      waiting = text
      last = text
      let also = also
      gate.unlock()
      also?(text)
      send()
    }
  }

  /// Sends what waits, if somebody listens. Sent under the lock, so that two
  /// threads do not send in the wrong order.
  private func send() {
    gate.lock()
    defer { gate.unlock() }
    guard let text = waiting, let heard, onScreen || !rests else { return }
    waiting = nil
    heard.sendEvent(what, ["json": text])
  }
}
