import CoreBluetooth
import FissaMobileFFI
import Foundation
import os

/// The phone's Bluetooth, doing what the node says (ADR-0010).
///
/// The node asks in commands, fetched by one thread that waits in
/// `fissa_radio_next`. What came of it goes back through `fissa_call` as the
/// operation `radio`. This class decides nothing: which phone to connect to
/// and which link to keep are the node's (`crates/fissa-node/src/app/radio.rs`).
///
/// A phone is both sides at once. As a peripheral it announces the tag in a
/// service UUID and publishes an L2CAP channel, whose PSM another phone reads
/// from a characteristic. As a central it looks for tags of its party,
/// reads that PSM and opens the channel. Android does the same in Radio.kt.
///
/// There is one radio for the app, like there is one node. Nothing of
/// CoreBluetooth is made before the node first asks for it, so the owner is
/// asked for Bluetooth when a party needs it and not at launch.
final class Radio: NSObject {
  static let shared = Radio()

  /// The first 32 bits of the service UUID a phone announces. The other 96
  /// are the tag. An iPhone can announce only a name and service UUIDs, and
  /// the name has no room for a tag. Also in Radio.kt.
  private static let announces: [UInt8] = [0xf1, 0x55, 0xa0, 0x01]

  /// The service that holds the PSM. Also in Radio.kt.
  private static let service = CBUUID(string: "F155A000-0D18-4F89-A2B6-50641CFDEF33")

  /// Apple's own characteristic for the PSM of an L2CAP channel: two bytes,
  /// the low one first.
  private static let psmCharacteristic = CBUUID(string: CBUUIDL2CAPPSMCharacteristicString)

  /// How long a connection may take to open. The node asks again after 30
  /// seconds, so this gives up before that.
  private static let opensWithin: TimeInterval = 20

  /// How often the search starts again. A search reports a phone once, and
  /// the node wants to hear of it for as long as it is there.
  private static let looksEvery: TimeInterval = 10

  /// How long a phone that was seen can be asked for.
  private static let remembers: TimeInterval = 120

  /// The most connections at once. The node keeps four links, and closes
  /// what is over that itself. This only stops a stranger from opening more
  /// than the phone has threads for.
  private static let most = 8

  /// How many looks in a row, ten seconds apart, may find the same write
  /// waiting before the connection is given up. The node ends such a link
  /// after 30 seconds, but a thread that waits in a write does not hear of
  /// it. Looks and not time: while iOS has the app stopped the clock runs
  /// on and nothing is written, and that is not the other phone's doing.
  private static let stuckAfter = 6

  /// Whether iOS lets Bluetooth go on when the app is off the screen. Not
  /// for an iPhone or iPad app on a Mac, whatever Info.plist says.
  private static let goesOn: Bool = {
    let modes = Bundle.main.object(forInfoDictionaryKey: "UIBackgroundModes") as? [String] ?? []
    return modes.contains("bluetooth-central") && modes.contains("bluetooth-peripheral")
      && !ProcessInfo.processInfo.isiOSAppOnMac
  }()

  private static let log = Logger(subsystem: "com.fissa.node", category: "radio")

  /// Everything below happens on this queue, CoreBluetooth's calls too.
  private let queue = DispatchQueue(label: "com.fissa.node.radio")

  /// Tells the node what happened, one event after the other.
  private let events = DispatchQueue(label: "com.fissa.node.radio.events")

  private let starting = NSLock()
  private var listens = false

  private var central: CBCentralManager?
  private var peripheral: CBPeripheralManager?

  /// What the node was last told about the radio.
  private var told: Bool?
  /// The app is off the screen.
  private var away = false

  /// The tag the node wants announced.
  private var tag: String?
  /// The party the node wants looked for: how a tag of it starts.
  private var party: String?

  /// The L2CAP channel that is published, and what is under way to it.
  private var psm: CBL2CAPPSM?
  private var publishing = false
  private var serving = false
  private var announced: String?

  private var looking: String?
  private var again: DispatchSourceTimer?
  private var watch: DispatchSourceTimer?

  /// The phones that were seen, by the name the node knows them under.
  private var seen: [String: (phone: CBPeripheral, at: Date)] = [:]
  /// The connections that are being opened.
  private var dials: [UUID: (phone: CBPeripheral, giveUp: DispatchWorkItem)] = [:]
  private var open: [UInt64: Connection] = [:]
  /// Phones this one connected to, whose link is over while another link
  /// with the same phone still runs. See `ended`.
  private var lingering: [UUID: CBPeripheral] = [:]
  /// The number of the last connection. The node knows a link by it.
  private var last: UInt64 = 0

  // MARK: What the module calls

  /// The node runs: start fetching what it asks. Safe to call again.
  func listen() {
    starting.lock()
    let first = !listens
    listens = true
    starting.unlock()
    if first {
      let thread = Thread { [self] in fetch() }
      thread.name = "fissa-radio"
      thread.start()
    }
    // The node only asks once it heard that it may. Nothing was touched
    // yet, so this says what is known without asking the owner.
    queue.async {
      self.told = nil
      self.settle()
    }
  }

  /// The app left the screen. The links stay: iOS wakes the app when
  /// something arrives on one. Announcing and looking are left as they are
  /// too, and iOS makes of them what it allows. From iOS 26, with a Live
  /// Activity on the screen, that is everything. Before it a search for all
  /// services finds nothing, and the tag is only seen by a phone that
  /// searches for exactly that one. So no new phone is found, and nobody
  /// is told of an error. `back` starts both again.
  ///
  /// Where iOS stops Bluetooth with the app, a connection that nobody reads
  /// is worse than none: the node is told the radio is gone.
  func leave() {
    queue.async {
      self.away = true
      self.settle()
    }
  }

  /// The app is back. Safe to call when it never left.
  func back() {
    queue.async {
      let was = self.away
      self.away = false
      if was, Self.goesOn {
        self.announced = nil
        self.lookAgain()
      }
      self.settle()
    }
  }

  // MARK: What the node asks

  private func fetch() {
    var command = [UInt8](repeating: 0, count: 1024)
    while true {
      let count = command.withUnsafeMutableBufferPointer {
        fissa_radio_next($0.baseAddress, $0.count, 5000)
      }
      if count < 0 {
        // The node does not run, so the call did not wait.
        Thread.sleep(forTimeInterval: 1)
        continue
      }
      guard count > 0,
        let read = try? JSONSerialization.jsonObject(with: Data(command[0..<count])),
        let asked = read as? [String: Any], let what = asked["do"] as? String
      else { continue }
      queue.async { self.obey(what, asked) }
    }
  }

  private func obey(_ what: String, _ asked: [String: Any]) {
    switch what {
    case "advertise":
      guard let tag = asked["tag"] as? String, Self.isHex(tag, digits: 24) else { return }
      self.tag = tag
      wake()
      work()
    case "scan":
      guard let party = asked["party"] as? String, Self.isHex(party, digits: 16) else { return }
      self.party = party
      wake()
      work()
    case "quiet":
      tag = nil
      party = nil
      hush()
    case "open":
      guard let device = asked["device"] as? String else { return }
      dial(device)
    default:
      break
    }
  }

  // MARK: Whether there is a radio

  /// Whether the owner may be asked for Bluetooth. Making a manager without
  /// the text in Info.plist ends the app, so a build without it has no
  /// radio.
  private static var mayAsk: Bool {
    guard Bundle.main.object(forInfoDictionaryKey: "NSBluetoothAlwaysUsageDescription") != nil
    else { return false }
    switch CBManager.authorization {
    case .denied, .restricted: return false
    default: return true
    }
  }

  /// Whether the radio can be used. Nil while the phone has not said.
  /// Before the node first asked, it is whether the owner can be asked.
  private var usable: Bool? {
    if away, !Self.goesOn { return false }
    guard let central, let peripheral else { return Self.mayAsk }
    // While the owner reads the question, iOS already says "not allowed".
    let asking = CBManager.authorization == .notDetermined
    var known = true
    for state in [central.state, peripheral.state] {
      switch state {
      case .poweredOn: break
      case .unknown: known = false
      case .unauthorized where asking: known = false
      // Off, refused, not there (every simulator), or starting again.
      default: return false
      }
    }
    return known ? true : nil
  }

  /// Makes the two managers. This is where iOS asks the owner, who has to
  /// be looking then.
  private func wake() {
    guard central == nil, Self.mayAsk, !away || CBManager.authorization == .allowedAlways
    else { return }
    central = CBCentralManager(
      delegate: self, queue: queue, options: [CBCentralManagerOptionShowPowerAlertKey: false])
    peripheral = CBPeripheralManager(
      delegate: self, queue: queue, options: [CBPeripheralManagerOptionShowPowerAlertKey: false])
  }

  /// Tells the node when the radio came or went, and acts on it.
  private func settle() {
    guard let usable else { return }
    if !usable {
      // The node asks again when the radio is back.
      tag = nil
      party = nil
      hush()
    }
    if told != usable {
      told = usable
      Self.log.info("radio \(usable ? "on" : "off", privacy: .public)")
      tell(["event": "state", "on": usable])
    }
    if usable { work() }
  }

  /// Does what the node last asked, as far as the radio is ready for it.
  private func work() {
    guard usable == true, let central, let peripheral else { return }
    if let tag { announce(tag, on: peripheral) }
    if let party, looking != party {
      looking = party
      look(on: central)
      let again = DispatchSource.makeTimerSource(queue: queue)
      again.schedule(deadline: .now() + Self.looksEvery, repeating: Self.looksEvery)
      again.setEventHandler { [weak self] in self?.lookAgain() }
      again.resume()
      self.again?.cancel()
      self.again = again
      Self.log.info("looking for party \(party, privacy: .public)")
    }
  }

  /// Stops announcing and looking, and closes every connection.
  private func hush() {
    again?.cancel()
    again = nil
    looking = nil
    for (_, dial) in dials {
      dial.giveUp.cancel()
      tell(["event": "failed", "device": dial.phone.identifier.uuidString])
    }
    if let central, central.state == .poweredOn {
      central.stopScan()
      dials.values.forEach { central.cancelPeripheralConnection($0.phone) }
      lingering.values.forEach { central.cancelPeripheralConnection($0) }
    }
    dials.removeAll()
    seen.removeAll()
    lingering.removeAll()
    // Each one reports itself closed when its threads are done.
    open.values.forEach { $0.close() }
    if let peripheral, peripheral.state == .poweredOn {
      peripheral.stopAdvertising()
      peripheral.removeAllServices()
      if let psm { peripheral.unpublishL2CAPChannel(psm) }
    }
    psm = nil
    serving = false
    announced = nil
  }

  // MARK: Announcing

  /// Three steps, each started when the one before is done: publish the
  /// channel, add the service that says its PSM, announce the tag.
  private func announce(_ tag: String, on peripheral: CBPeripheralManager) {
    guard let psm else {
      if !publishing {
        publishing = true
        peripheral.publishL2CAPChannel(withEncryption: false)
      }
      return
    }
    guard serving else { return }
    guard announced != tag, let uuid = Self.uuid(of: tag) else { return }
    peripheral.stopAdvertising()
    peripheral.startAdvertising([CBAdvertisementDataServiceUUIDsKey: [uuid]])
    announced = tag
    Self.log.info("announcing \(tag, privacy: .public), psm \(psm, privacy: .public)")
  }

  // MARK: Looking

  private func look(on central: CBCentralManager) {
    // Every service: iOS cannot search for a UUID by how it starts. Off the
    // screen this may find nothing. See `leave`.
    central.scanForPeripherals(withServices: nil, options: nil)
  }

  private func lookAgain() {
    guard usable == true, looking != nil, let central else { return }
    let old = Date().addingTimeInterval(-Self.remembers)
    seen = seen.filter { $0.value.at > old }
    central.stopScan()
    look(on: central)
  }

  // MARK: Connecting

  private func dial(_ device: String) {
    let known =
      seen[device]?.phone
      ?? UUID(uuidString: device).flatMap {
        central?.retrievePeripherals(withIdentifiers: [$0]).first
      }
    guard usable == true, let central, let phone = known else {
      tell(["event": "failed", "device": device])
      return
    }
    guard dials[phone.identifier] == nil else { return }
    let giveUp = DispatchWorkItem { [weak self] in self?.failed(phone) }
    dials[phone.identifier] = (phone, giveUp)
    queue.asyncAfter(deadline: .now() + Self.opensWithin, execute: giveUp)
    phone.delegate = self
    central.connect(phone, options: nil)
    Self.log.info("opening to \(device)")
  }

  /// A connection that was asked for did not open.
  private func failed(_ phone: CBPeripheral) {
    guard let dial = dials.removeValue(forKey: phone.identifier) else { return }
    dial.giveUp.cancel()
    if let central, central.state == .poweredOn {
      central.cancelPeripheralConnection(phone)
    }
    Self.log.info("could not open to \(phone.identifier.uuidString)")
    tell(["event": "failed", "device": phone.identifier.uuidString])
  }

  /// A channel is open, either way round: it gets a number and its threads.
  private func adopt(_ channel: CBL2CAPChannel, device: String, dialed phone: CBPeripheral?) {
    guard open.count < Self.most, channel.inputStream != nil, channel.outputStream != nil else {
      if let phone {
        central?.cancelPeripheralConnection(phone)
        tell(["event": "failed", "device": device])
      }
      return
    }
    last += 1
    let link = last
    let connection = Connection(link: link, channel: channel, dialed: phone) { [weak self] in
      self?.queue.async { self?.ended(link) }
    }
    open[link] = connection
    Self.log.info(
      "link \(link, privacy: .public) opened, \(phone == nil ? "answered" : "dialed", privacy: .public)"
    )
    // The node hears of the link before a byte of it moves: a number it
    // does not know means "close the connection".
    events.async {
      Self.say(["event": "opened", "link": link, "device": device, "dialed": phone != nil])
      connection.start()
    }
    if watch == nil {
      let watch = DispatchSource.makeTimerSource(queue: queue)
      watch.schedule(deadline: .now() + 10, repeating: 10)
      watch.setEventHandler { [weak self] in self?.check() }
      watch.resume()
      self.watch = watch
    }
  }

  /// A connection's threads are done.
  private func ended(_ link: UInt64) {
    guard let connection = open.removeValue(forKey: link) else { return }
    // Two phones that asked for each other at once have two channels, and
    // maybe one radio connection under both. The node ends one channel.
    // Hanging up here could take the other one along, so that waits until
    // no channel with that phone is left.
    let other = connection.peer
    if let phone = connection.dialed { lingering[other] = phone }
    if !open.values.contains(where: { $0.peer == other }),
      let phone = lingering.removeValue(forKey: other),
      let central, central.state == .poweredOn
    {
      central.cancelPeripheralConnection(phone)
    }
    let (heard, said) = connection.carried
    Self.log.info(
      "link \(link, privacy: .public) closed: \(heard, privacy: .public) bytes in, \(said, privacy: .public) out"
    )
    tell(["event": "closed", "link": link])
    if open.isEmpty {
      watch?.cancel()
      watch = nil
    }
  }

  /// Every ten seconds while a connection is open: says what each carried,
  /// and gives up one whose other end takes nothing.
  private func check() {
    for connection in open.values {
      if let (heard, said) = connection.carriedMore() {
        Self.log.info(
          "link \(connection.link, privacy: .public): \(heard, privacy: .public) bytes in, \(said, privacy: .public) out"
        )
      }
      if connection.isStuck(after: Self.stuckAfter) {
        Self.log.info("link \(connection.link, privacy: .public) takes no bytes")
        connection.close()
        if let phone = connection.dialed, let central, central.state == .poweredOn {
          central.cancelPeripheralConnection(phone)
        }
      }
    }
  }

  // MARK: Telling the node

  private func tell(_ event: [String: Any]) {
    events.async { Self.say(event) }
  }

  private static func say(_ event: [String: Any]) {
    guard let json = try? JSONSerialization.data(withJSONObject: event),
      let text = String(data: json, encoding: .utf8)
    else { return }
    // The answer says nothing the radio acts on.
    fissa_string_free(text.withCString { fissa_call("radio", $0) })
  }

  // MARK: Tags

  private static func isHex(_ text: String, digits: Int) -> Bool {
    text.utf8.count == digits
      && text.utf8.allSatisfy { ($0 >= 0x30 && $0 <= 0x39) || ($0 >= 0x61 && $0 <= 0x66) }
  }

  /// The service UUID that announces a tag.
  private static func uuid(of tag: String) -> CBUUID? {
    guard isHex(tag, digits: 24) else { return nil }
    var bytes = announces
    var digits = tag.utf8.makeIterator()
    while let high = digits.next(), let low = digits.next() {
      guard let byte = UInt8(String(decoding: [high, low], as: UTF8.self), radix: 16) else {
        return nil
      }
      bytes.append(byte)
    }
    return CBUUID(data: Data(bytes))
  }

  /// The tag a service UUID announces, if it is one of ours.
  private static func tag(of uuid: CBUUID) -> String? {
    let bytes = [UInt8](uuid.data)
    guard bytes.count == 16, Array(bytes[0..<4]) == announces else { return nil }
    return bytes[4...].map { String(format: "%02x", $0) }.joined()
  }
}

// MARK: - As a central

extension Radio: CBCentralManagerDelegate, CBPeripheralDelegate {
  func centralManagerDidUpdateState(_ central: CBCentralManager) {
    settle()
  }

  func centralManager(
    _ central: CBCentralManager, didDiscover phone: CBPeripheral,
    advertisementData: [String: Any], rssi: NSNumber
  ) {
    guard let party,
      let uuids = advertisementData[CBAdvertisementDataServiceUUIDsKey] as? [CBUUID]
    else { return }
    for uuid in uuids {
      guard let tag = Self.tag(of: uuid), tag.hasPrefix(party) else { continue }
      let device = phone.identifier.uuidString
      if seen[device] == nil {
        Self.log.info("saw \(tag, privacy: .public)")
      }
      // Kept, or CoreBluetooth forgets the phone before it is asked for.
      seen[device] = (phone, Date())
      tell(["event": "seen", "device": device, "tag": tag])
    }
  }

  func centralManager(_ central: CBCentralManager, didConnect phone: CBPeripheral) {
    guard dials[phone.identifier] != nil else {
      central.cancelPeripheralConnection(phone)
      return
    }
    phone.discoverServices([Self.service])
  }

  func centralManager(
    _ central: CBCentralManager, didFailToConnect phone: CBPeripheral, error: Error?
  ) {
    failed(phone)
  }

  func centralManager(
    _ central: CBCentralManager, didDisconnectPeripheral phone: CBPeripheral, error: Error?
  ) {
    failed(phone)
    // The channel went with the connection. Its streams say so too.
    open.values.filter { $0.dialed === phone }.forEach { $0.close() }
  }

  func peripheral(_ phone: CBPeripheral, didDiscoverServices error: Error?) {
    guard dials[phone.identifier] != nil else { return }
    guard let service = phone.services?.first(where: { $0.uuid == Self.service }) else {
      failed(phone)
      return
    }
    phone.discoverCharacteristics([Self.psmCharacteristic], for: service)
  }

  func peripheral(
    _ phone: CBPeripheral, didDiscoverCharacteristicsFor service: CBService, error: Error?
  ) {
    guard dials[phone.identifier] != nil else { return }
    guard
      let says = service.characteristics?.first(where: { $0.uuid == Self.psmCharacteristic })
    else {
      failed(phone)
      return
    }
    phone.readValue(for: says)
  }

  func peripheral(
    _ phone: CBPeripheral, didUpdateValueFor characteristic: CBCharacteristic, error: Error?
  ) {
    guard dials[phone.identifier] != nil, characteristic.uuid == Self.psmCharacteristic else {
      return
    }
    guard let value = characteristic.value, value.count >= 2 else {
      failed(phone)
      return
    }
    let psm = UInt16(value[value.startIndex]) | UInt16(value[value.startIndex + 1]) << 8
    guard psm != 0 else {
      failed(phone)
      return
    }
    phone.openL2CAPChannel(CBL2CAPPSM(psm))
  }

  func peripheral(_ phone: CBPeripheral, didOpen channel: CBL2CAPChannel?, error: Error?) {
    guard let dial = dials[phone.identifier] else { return }
    guard let channel, error == nil else {
      failed(phone)
      return
    }
    dial.giveUp.cancel()
    dials[phone.identifier] = nil
    adopt(channel, device: phone.identifier.uuidString, dialed: phone)
  }
}

// MARK: - As a peripheral

extension Radio: CBPeripheralManagerDelegate {
  func peripheralManagerDidUpdateState(_ peripheral: CBPeripheralManager) {
    if peripheral.state != .poweredOn {
      // What was published went with the radio.
      publishing = false
      psm = nil
      serving = false
      announced = nil
    }
    settle()
  }

  func peripheralManager(
    _ peripheral: CBPeripheralManager, didPublishL2CAPChannel PSM: CBL2CAPPSM, error: Error?
  ) {
    publishing = false
    guard error == nil else {
      Self.log.error("no channel: \(String(describing: error), privacy: .public)")
      return
    }
    guard tag != nil, psm == nil, usable == true else {
      // The node went quiet in the meantime.
      peripheral.unpublishL2CAPChannel(PSM)
      return
    }
    psm = PSM
    // No value of its own: every read is answered below, with the PSM of
    // the channel that is published then.
    let says = CBMutableCharacteristic(
      type: Self.psmCharacteristic, properties: .read, value: nil, permissions: .readable)
    let service = CBMutableService(type: Self.service, primary: true)
    service.characteristics = [says]
    peripheral.add(service)
  }

  func peripheralManager(
    _ peripheral: CBPeripheralManager, didAdd service: CBService, error: Error?
  ) {
    guard error == nil, psm != nil else { return }
    serving = true
    work()
  }

  func peripheralManagerDidStartAdvertising(_ peripheral: CBPeripheralManager, error: Error?) {
    guard let error else { return }
    Self.log.error("not announcing: \(String(describing: error), privacy: .public)")
    announced = nil
  }

  func peripheralManager(_ peripheral: CBPeripheralManager, didReceiveRead request: CBATTRequest) {
    guard request.characteristic.uuid == Self.psmCharacteristic, let psm else {
      peripheral.respond(to: request, withResult: .attributeNotFound)
      return
    }
    let value = Data([UInt8(psm & 0xff), UInt8(psm >> 8)])
    guard request.offset <= value.count else {
      peripheral.respond(to: request, withResult: .invalidOffset)
      return
    }
    request.value = value.subdata(in: request.offset..<value.count)
    peripheral.respond(to: request, withResult: .success)
  }

  func peripheralManager(
    _ peripheral: CBPeripheralManager, didOpen channel: CBL2CAPChannel?, error: Error?
  ) {
    guard let channel, error == nil, usable == true, tag != nil else { return }
    adopt(channel, device: channel.peer.identifier.uuidString, dialed: nil)
  }
}

/// One connection: an L2CAP channel, and the two threads that carry its
/// bytes to and from the node.
///
/// One thread owns the streams and reads. It hands what it reads to
/// `fissa_link_received`, which waits while the node is behind: then this
/// thread reads nothing, the channel fills, and the other phone stops
/// sending. The other thread waits in `fissa_link_next` and writes. They
/// never wait for each other, so a full channel one way does not stop the
/// other way.
private final class Connection: NSObject, StreamDelegate {
  /// How many bytes cross the door in one call.
  private static let piece = 4096

  let link: UInt64
  /// The phone this one connected to, when it was this one that asked.
  let dialed: CBPeripheral?
  /// What the system calls the phone at the other end.
  let peer: UUID

  /// Kept until the end: the streams close when the channel goes.
  private let channel: CBL2CAPChannel
  private let over: () -> Void

  private let lock = NSLock()
  private var closed = false
  private var loop: CFRunLoop?
  private var writing = false
  /// How often in a row `isStuck` found the same write waiting.
  private var waits = 0
  private var heard = 0
  private var said = 0
  private var shown = (0, 0)

  init(link: UInt64, channel: CBL2CAPChannel, dialed: CBPeripheral?, over: @escaping () -> Void) {
    self.link = link
    self.channel = channel
    self.dialed = dialed
    self.peer = channel.peer.identifier
    self.over = over
  }

  /// Starts the two threads. `over` is called once, when they are done.
  func start() {
    // Closed before it began: there are no threads to say so.
    guard !isClosed else {
      over()
      return
    }
    let reader = Thread { [self] in read() }
    reader.name = "fissa-link-\(link)-in"
    reader.start()
    let writer = Thread { [self] in write() }
    writer.name = "fissa-link-\(link)-out"
    writer.start()
  }

  /// Ends the connection, from any thread. The reading thread closes the
  /// streams, which also ends a write that waits.
  func close() {
    lock.lock()
    let loop = self.loop
    closed = true
    lock.unlock()
    if let loop { CFRunLoopStop(loop) }
  }

  /// How many bytes came in and went out.
  var carried: (Int, Int) {
    lock.lock()
    defer { lock.unlock() }
    return (heard, said)
  }

  /// The same, but only when it changed since the last time it was asked.
  func carriedMore() -> (Int, Int)? {
    lock.lock()
    defer { lock.unlock() }
    guard shown != (heard, said) else { return nil }
    shown = (heard, said)
    return shown
  }

  /// Whether this many looks in a row found the same write waiting. Every
  /// call is a look.
  func isStuck(after looks: Int) -> Bool {
    lock.lock()
    defer { lock.unlock() }
    guard writing else { return false }
    waits += 1
    return waits > looks
  }

  private var isClosed: Bool {
    lock.lock()
    defer { lock.unlock() }
    return closed
  }

  private func note(_ change: (Connection) -> Void) {
    lock.lock()
    change(self)
    lock.unlock()
  }

  private func read() {
    guard let input = channel.inputStream, let output = channel.outputStream else {
      over()
      return
    }
    // The streams of a channel are driven by a run loop. This thread's.
    input.delegate = self
    input.schedule(in: .current, forMode: .default)
    output.schedule(in: .current, forMode: .default)
    input.open()
    output.open()
    note { $0.loop = CFRunLoopGetCurrent() }

    var bytes = [UInt8](repeating: 0, count: Self.piece)
    while !isClosed {
      // A second at most, so that an event that never came costs a second
      // and not the link.
      if !RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 1)) {
        // The run loop has nothing to wait for. Do not spin.
        Thread.sleep(forTimeInterval: 0.05)
      }
      while !isClosed, input.hasBytesAvailable {
        let count = input.read(&bytes, maxLength: bytes.count)
        guard count > 0 else {
          close()
          break
        }
        note { $0.heard += count }
        // Waits for as long as the node is behind.
        if fissa_link_received(link, bytes, count) != 0 {
          close()
        }
      }
      switch input.streamStatus {
      case .atEnd, .closed, .error: close()
      default: break
      }
    }

    note { $0.loop = nil }
    input.delegate = nil
    input.remove(from: .current, forMode: .default)
    output.remove(from: .current, forMode: .default)
    input.close()
    output.close()
    over()
  }

  /// Ends the wait in the run loop, so that `read` looks at the stream.
  func stream(_ stream: Stream, handle event: Stream.Event) {
    if event.contains(.errorOccurred) || event.contains(.endEncountered) {
      close()
    }
    CFRunLoopStop(CFRunLoopGetCurrent())
  }

  private func write() {
    guard let output = channel.outputStream else { return }
    var bytes = [UInt8](repeating: 0, count: Self.piece)
    sending: while !isClosed {
      let count = bytes.withUnsafeMutableBufferPointer {
        fissa_link_next(link, $0.baseAddress, $0.count, 1000)
      }
      if count < 0 { break }  // The node ended the link.
      if count == 0 { continue }
      note {
        $0.writing = true
        $0.waits = 0
      }
      var sent = 0
      while sent < count {
        if isClosed { break sending }
        switch output.streamStatus {
        case .notOpen, .opening:
          Thread.sleep(forTimeInterval: 0.01)
          continue
        case .atEnd, .closed, .error:
          break sending
        default:
          break
        }
        // Waits until the channel takes at least one byte.
        let wrote = bytes.withUnsafeBufferPointer {
          output.write($0.baseAddress! + sent, maxLength: count - sent)
        }
        if wrote < 0 { break sending }
        if wrote == 0 { Thread.sleep(forTimeInterval: 0.01) }
        sent += wrote
      }
      note {
        $0.writing = false
        $0.said += count
      }
    }
    close()
  }
}
