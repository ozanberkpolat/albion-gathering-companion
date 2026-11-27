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
        let wallet = v.today?.silver ?? 0
        if d.bool(forKey: "focusNote"), v.premium_info?.active == true, let a = v.advice,
           let r = a.ladder.filter({ $0.capital <= wallet && $0.gain > 0 }).max(by: { $0.gain < $1.gain }) {
            let today = Calendar.current.startOfDay(for: Date()).timeIntervalSince1970
            if d.double(forKey: "focusNoteDay") < today {
                d.set(today, forKey: "focusNoteDay")
                notify("Today's focus", "T\(r.tier) \(r.refined): buy, refine with focus and sell in \(a.bonus_city), \(signed(r.gain))")
            }
        }
    }

    private func notify(_ title: String, _ body: String) { postNotification(title, body) }
}

/// A local notification from the app (it carries the app's icon).
func postNotification(_ title: String, _ body: String) {
    UNUserNotificationCenter.current().requestAuthorization(options: [.alert]) { ok, _ in
        guard ok else { return }
        let n = UNMutableNotificationContent()
        n.title = title
        n.body = body
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: n, trigger: nil))
    }
}

/// Update check: the repo's VERSION file against this build's version, at launch and every 6
/// hours. "Update" runs the one-command installer in Terminal (the user sees it build; the
/// password is asked only when the capture helper changed). After an update the app says so
/// once, with its icon.
@MainActor
final class Updater: ObservableObject {
    static let shared = Updater()
    static let repo = "https://raw.githubusercontent.com/ozanberkpolat/albion-gathering-companion/main"
    @Published var available: String?
    private var timer: Timer?

    var current: String { Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0" }

    func start() {
        announceIfUpdated()
        check()
        timer = Timer.scheduledTimer(withTimeInterval: 6 * 3600, repeats: true) { _ in
            Task { @MainActor in Updater.shared.check() }
        }
    }

    func check() {
        guard let url = URL(string: Self.repo + "/VERSION") else { return }
        URLSession.shared.dataTask(with: url) { data, _, _ in
            let v = data.flatMap { String(data: $0, encoding: .utf8) }?.trimmingCharacters(in: .whitespacesAndNewlines)
            Task { @MainActor in
                let me = Updater.shared
                me.available = v.flatMap { Updater.newer($0, than: me.current) ? $0 : nil }
            }
        }.resume()
    }

    /// "0.10.0" > "0.9.3".
    nonisolated static func newer(_ a: String, than b: String) -> Bool {
        let x = a.split(separator: ".").map { Int($0) ?? 0 }, y = b.split(separator: ".").map { Int($0) ?? 0 }
        for i in 0..<max(x.count, y.count) {
            let p = i < x.count ? x[i] : 0, q = i < y.count ? y[i] : 0
            if p != q { return p > q }
        }
        return false
    }

    func update() {
        let f = FileManager.default.temporaryDirectory.appendingPathComponent("Update Albion Gathering Companion.command")
        let script = "#!/bin/sh\ncurl -fsSL \(Self.repo)/install.sh | sh\n"
        try? script.write(to: f, atomically: true, encoding: .utf8)
        try? FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: f.path)
        NSWorkspace.shared.open(f)
    }

    private func announceIfUpdated() {
        let build = Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? ""
        let d = UserDefaults.standard
        if let last = d.string(forKey: "lastBuild"), last != build {
            postNotification("Albion Gathering Companion updated", "Version \(current) is installed.")
        }
        d.set(build, forKey: "lastBuild")
    }
}
