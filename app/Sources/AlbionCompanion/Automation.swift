import AppKit
import ServiceManagement
@preconcurrency import UserNotifications

/// Things the app does by itself (Settings › Automation): start at login and a daily focus
/// note. Only the app acts; nothing touches the game.
@MainActor
final class Automation {
    static let shared = Automation()
    private var sub: Any?

    private var gameWatch: Any?

    func start() {
        applyLoginItem()
        // one game run = one session: starting the game client ends the
        // previous session (archived) and opens a new one. The 30-minute idle split stays.
        gameWatch = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didLaunchApplicationNotification, object: nil, queue: .main) { n in
            let app = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
            guard app?.executableURL?.lastPathComponent == "Albion Online Client" else { return }
            MainActor.assumeIsolated { Agent.shared.restartSession() }
        }
        sub = Agent.shared.$view.receive(on: RunLoop.main).sink { [weak self] v in
            if let v { self?.check(v) }
        }
    }

    /// "Start at login" (default on): registers the app as a login item.
    func applyLoginItem() {
        let on = UserDefaults.standard.object(forKey: "loginItem") as? Bool ?? true
        let s = SMAppService.mainApp
        do {
            if on, s.status != .enabled { try s.register() }
            if !on, s.status == .enabled { try s.unregister() }
            UserDefaults.standard.removeObject(forKey: "loginItemError")
        } catch {
            // an ad-hoc signed app may need approval in System Settings › Login Items
            UserDefaults.standard.set("Could not set: \(error.localizedDescription). Allow it in System Settings › General › Login Items.", forKey: "loginItemError")
        }
    }

    /// Once a day: what today's focus is best spent on.
    private func check(_ v: GameView) {
        let d = UserDefaults.standard
        if d.bool(forKey: "focusNote"), let p = v.premium_info, p.active, let f = p.focus.first {
            let today = Calendar.current.startOfDay(for: Date()).timeIntervalSince1970
            if d.double(forKey: "focusNoteDay") < today {
                d.set(today, forKey: "focusNoteDay")
                notify("Today's focus", "\(f.name): refine with focus in \(f.refine_city), sell in \(f.sell_city), \(signed(f.profit))")
            }
        }
    }

    private func notify(_ title: String, _ body: String) {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert]) { ok, _ in
            guard ok else { return }
            let n = UNMutableNotificationContent()
            n.title = title
            n.body = body
            UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: n, trigger: nil))
        }
    }
}
