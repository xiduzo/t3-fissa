import Foundation
import Network
import dnssd

/// Announces this device's node on the local network and finds the others,
/// through Bonjour.
///
/// p2panda announces itself with multicast it sends from its own socket. iOS
/// refuses that to an app without Apple's multicast entitlement, and says
/// nothing when it does. Bonjour multicasts on the app's behalf and needs
/// only the Local Network permission, with the service named under
/// `NSBonjourServices` in Info.plist.
final class RoomFinder {
  /// The service every Fissa announces. Also in `app.json` and RoomFinder.kt.
  static let service = "_fissa._udp"

  private let queue = DispatchQueue(label: "com.fissa.node.room")
  private let found: (_ id: String, _ address: String) -> Void

  private var mine: (id: String, port: UInt16)?
  private var advert: DNSServiceRef?
  private var browser: NWBrowser?
  private var lookups: [String: NWConnection] = [:]

  /// `found` gets a device's node id and an `ip:port` it listens on. It runs
  /// on the finder's own queue, more than once per device.
  init(found: @escaping (_ id: String, _ address: String) -> Void) {
    self.found = found
  }

  /// Starts announcing `id` on `port` and looking for others. Calling it
  /// again with the same values does nothing.
  func start(id: String, port: UInt16) {
    queue.async {
      if let mine = self.mine, mine.id == id, mine.port == port, self.browser != nil {
        return
      }
      self.close()
      self.mine = (id, port)
      self.open()
    }
  }

  /// Stops both until the next `start`.
  func stop() {
    queue.async {
      self.close()
      self.mine = nil
    }
  }

  /// iOS is about to stop the app: it suspends the app's sockets, and an
  /// advert for a device that cannot answer is worse than none.
  func pause() {
    queue.async { self.close() }
  }

  /// The app runs again: announce and look anew. Also when nothing was
  /// closed, because a browser that iOS suspended stays silent.
  func restart() {
    queue.async {
      guard self.mine != nil else { return }
      self.close()
      self.open()
    }
  }

  private func open() {
    guard let mine else { return }
    announce(id: mine.id, port: mine.port)
    browse(except: mine.id)
  }

  private func close() {
    if let advert {
      DNSServiceRefDeallocate(advert)
    }
    advert = nil
    browser?.cancel()
    browser = nil
    lookups.values.forEach { $0.cancel() }
    lookups.removeAll()
  }

  private func announce(id: String, port: UInt16) {
    // One TXT entry: a length byte, then `id=<the node id>`.
    let entry = Array("id=\(id)".utf8)
    guard entry.count <= 255 else { return }
    let record = [UInt8(entry.count)] + entry
    var ref: DNSServiceRef?
    // The name only has to be unique in the room; Bonjour renames a clash.
    let status = DNSServiceRegister(
      &ref, 0, 0, String(id.prefix(16)), Self.service, nil, nil,
      port.bigEndian, UInt16(record.count), record, nil, nil)
    guard status == kDNSServiceErr_NoError, let ref else { return }
    DNSServiceSetDispatchQueue(ref, queue)
    advert = ref
  }

  private func browse(except own: String) {
    let browser = NWBrowser(
      for: .bonjourWithTXTRecord(type: Self.service, domain: nil), using: NWParameters())
    browser.browseResultsChangedHandler = { [weak self] _, changes in
      for change in changes {
        switch change {
        case .added(let result), .changed(old: _, new: let result, flags: _):
          self?.lookUp(result, except: own)
        default:
          break
        }
      }
    }
    browser.start(queue: queue)
    self.browser = browser
  }

  /// A browse result names a service, not an address. A UDP connection to it
  /// resolves the name without sending anything.
  private func lookUp(_ result: NWBrowser.Result, except own: String) {
    guard case .bonjour(let txt) = result.metadata, let id = txt["id"], id != own,
      Self.isNodeId(id)
    else { return }
    lookups[id]?.cancel()
    let parameters = NWParameters.udp
    if let ip = parameters.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options {
      ip.version = .v4
    }
    let connection = NWConnection(to: result.endpoint, using: parameters)
    lookups[id] = connection
    connection.stateUpdateHandler = { [weak self, weak connection] state in
      guard let self, let connection else { return }
      switch state {
      case .ready:
        if case .hostPort(let host, let port)? = connection.currentPath?.remoteEndpoint,
          let address = Self.address(host, port)
        {
          self.found(id, address)
        }
        self.done(id, connection)
      case .failed, .cancelled:
        self.done(id, connection)
      default:
        break
      }
    }
    connection.start(queue: queue)
  }

  private func done(_ id: String, _ connection: NWConnection) {
    if lookups[id] === connection {
      lookups[id] = nil
    }
    if connection.state != .cancelled {
      connection.cancel()
    }
  }

  /// A node id is a public key: 64 hex digits. Anything else in a TXT record
  /// is not passed on.
  private static func isNodeId(_ text: String) -> Bool {
    text.utf8.count == 64 && text.utf8.allSatisfy { isxdigit(Int32($0)) != 0 }
  }

  private static func address(_ host: NWEndpoint.Host, _ port: NWEndpoint.Port) -> String? {
    guard case .ipv4(let ip) = host else { return nil }
    // The description can end in the interface, as in `192.168.1.7%en0`.
    let plain = "\(ip)".split(separator: "%").first.map(String.init) ?? ""
    return plain.isEmpty ? nil : "\(plain):\(port.rawValue)"
  }
}
