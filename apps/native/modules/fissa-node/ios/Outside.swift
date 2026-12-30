import FissaMobileFFI
import Foundation
import UIKit
import UserNotifications
import os

/// What this phone does for the party while the app is off the screen, and
/// what it takes to leave and come back well.
///
/// iOS stops an app shortly after it leaves the screen. The Bluetooth
/// background modes wake it for a moment when another phone says something
/// over a link, and the Live Activity has a button that wakes it by hand.
/// Between those moments nothing here runs. So the player's phone hands its
/// speaker some songs before it goes, and asks to be opened before they
/// run out.
///
/// Everything here is on the main thread, unless it says otherwise.
final class Outside {
  static let shared = Outside()

  /// How long the app stays awake after it left the screen, or after the
  /// button. iOS gives about 30 seconds and ends an app that takes more.
  private static let staysFor: TimeInterval = 25

  /// How long before the music stops the owner hears of it.
  private static let warnsBefore: TimeInterval = 60

  /// The player hands over its songs in the first seconds away, which moves
  /// the end of the music. A reminder sooner than this would be wrong.
  private static let settlesIn: TimeInterval = 15

  private static let reminder = "com.fissa.music-stops"

  /// What expo-widgets posts when a button of a Live Activity is pressed.
  /// Its intent is a `LiveActivityIntent`, so it runs in this process, also
  /// when iOS had to start the app for it.
  private static let pressed = Notification.Name("onExpoWidgetsUserInteraction")

  private static let log = Logger(subsystem: "com.fissa.node", category: "outside")

  /// Keeps `away` in the order it was said.
  private let calls = DispatchQueue(label: "com.fissa.node.away", qos: .userInitiated)

  /// The reminder is set and taken back here, one after the other. These
  /// calls look instant and are not: each waits for another process, which
  /// held the main thread for a minute on an iPad that had just started.
  private let reminders = DispatchQueue(label: "com.fissa.node.reminders", qos: .utility)

  private struct Glance: Decodable {
    struct Party: Decodable {
      let over: Bool
      let iAmThePlayer: Bool
      let musicUntilMs: Double?
    }
    let party: Party?
  }

  private weak var finder: RoomFinder?
  private var watches = false
  private var runs = false
  private var onScreen = true
  private var glance: Glance?
  private var task = UIBackgroundTaskIdentifier.invalid
  private var stay: DispatchWorkItem?
  private var awake = false
  private var asked = false

  // MARK: What the module calls

  /// JavaScript started. From any thread.
  func begin(finder: RoomFinder) {
    DispatchQueue.main.async { [self] in
      self.finder = finder
      guard !watches else { return }
      watches = true
      NotificationCenter.default.addObserver(
        forName: Self.pressed, object: nil, queue: nil
      ) { _ in
        // The intent is done when this returns, and the app may stop then.
        // So the time is asked for before that.
        if Thread.isMainThread {
          self.wake()
        } else {
          DispatchQueue.main.sync { self.wake() }
        }
      }
      // Started for the button on a Live Activity, or for Bluetooth.
      if UIApplication.shared.applicationState == .background { left() }
    }
  }

  /// The node answers from now on. From any thread.
  func started() {
    DispatchQueue.main.async { [self] in
      runs = true
      if !onScreen { say(away: true) }
    }
  }

  /// The app left the screen.
  func left() {
    onScreen = false
    Pump.view.screen(false)
    Radio.shared.leave()
    stayAwake()
    say(away: true)
    keepScreenOn()
    remind()
  }

  /// The app is back. Safe to call when it never left.
  func back() {
    guard !onScreen else { return }
    onScreen = true
    say(away: false)
    letGo()
    finder?.restart()
    Radio.shared.back()
    Pump.view.screen(true)
    keepScreenOn()
    remind()
  }

  /// The owner looks at the app, with no question of iOS over it. When the
  /// app comes back this follows `back`. A question about Bluetooth also
  /// ends in it, and one about notifications had to wait for that.
  func active() {
    back()
    ask()
  }

  /// The node has a new line. From the pump's thread.
  func heard(_ json: String) {
    guard let glance = try? JSONDecoder().decode(Glance.self, from: Data(json.utf8)) else {
      Self.log.error("cannot read the glance")
      return
    }
    DispatchQueue.main.async { [self] in
      self.glance = glance
      keepScreenOn()
      remind()
      ask()
    }
  }

  // MARK: Staying awake

  /// Somebody pressed the button outside the app: some seconds to find the
  /// others and hear what was missed.
  private func wake() {
    guard !onScreen else { return }
    Self.log.info("asked to sync")
    stayAwake()
    finder?.restart()
    Radio.shared.back()
    Radio.shared.leave()
    say(away: true)
  }

  private func stayAwake() {
    stay?.cancel()
    if task == .invalid {
      task = UIApplication.shared.beginBackgroundTask(withName: "fissa-party") { [weak self] in
        self?.rest()
      }
    }
    awake = true
    let stay = DispatchWorkItem { [weak self] in self?.rest() }
    self.stay = stay
    DispatchQueue.main.asyncAfter(deadline: .now() + Self.staysFor, execute: stay)
  }

  /// The time is up. An advert on the network for a phone that will not
  /// answer is worse than none. The Bluetooth links stay.
  private func rest() {
    guard awake else { return }
    if !onScreen { finder?.pause() }
    letGo()
  }

  private func letGo() {
    stay?.cancel()
    stay = nil
    awake = false
    guard task != .invalid else { return }
    UIApplication.shared.endBackgroundTask(task)
    task = .invalid
  }

  private func say(away: Bool) {
    guard runs else { return }
    calls.async { _ = FissaNodeModule.answer("away", #"{"away":\#(away)}"#) }
  }

  // MARK: The player's phone

  private var isPlayer: Bool {
    guard let party = glance?.party else { return false }
    return party.iAmThePlayer && !party.over
  }

  /// A phone that plays for the room and lies on a table with Fissa open
  /// must not lock itself: then iOS would stop it.
  private var holdsScreen = false

  private func keepScreenOn() {
    let holds = onScreen && isPlayer
    // Only on a change, so that this does not undo what others set.
    guard holds != holdsScreen else { return }
    holdsScreen = holds
    UIApplication.shared.isIdleTimerDisabled = holds
  }

  /// One reminder, for shortly before the music stops. Moved with every
  /// change, and gone when the app is open or another phone plays.
  private func remind() {
    guard !onScreen, isPlayer, let until = glance?.party?.musicUntilMs else {
      let over = onScreen || !isPlayer
      reminders.async {
        let center = UNUserNotificationCenter.current()
        center.removePendingNotificationRequests(withIdentifiers: [Self.reminder])
        if over {
          center.removeDeliveredNotifications(withIdentifiers: [Self.reminder])
        }
      }
      return
    }
    let left = until / 1000 - Date().timeIntervalSince1970
    guard left > 0 else { return }
    let content = UNMutableNotificationContent()
    content.title = "The music stops after this song"
    content.body = "Open Fissa to keep it going."
    content.sound = .default
    let trigger = UNTimeIntervalNotificationTrigger(
      timeInterval: max(left - Self.warnsBefore, Self.settlesIn), repeats: false)
    let request = UNNotificationRequest(
      identifier: Self.reminder, content: content, trigger: trigger)
    // The same name, so it takes the place of the one before. Without the
    // owner's permission iOS refuses it, and that is fine.
    reminders.async {
      UNUserNotificationCenter.current().add(request) { _ in }
    }
  }

  /// Asks for notifications when they first have a use: this phone plays
  /// for the party, and its owner is looking.
  private func ask() {
    guard onScreen, isPlayer, !asked, UIApplication.shared.applicationState == .active
    else { return }
    asked = true
    reminders.async {
      let center = UNUserNotificationCenter.current()
      center.getNotificationSettings { settings in
        guard settings.authorizationStatus == .notDetermined else { return }
        center.requestAuthorization(options: [.alert, .sound]) { _, _ in }
      }
    }
  }
}
