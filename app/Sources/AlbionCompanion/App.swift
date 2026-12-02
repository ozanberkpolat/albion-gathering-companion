import SwiftUI

@main
struct AlbionCompanionApp: App {
    @ObservedObject private var agent = Agent.shared
    @NSApplicationDelegateAdaptor private var delegate: AppDelegate

    init() {
        registerFonts()
        Task { @MainActor in
            Agent.shared.start()
            Automation.shared.start()
            Updater.shared.start()
        }
    }

    var body: some Scene {
        // the menu bar leaf only opens the window (no panel, no overlay since 2026-11-27)
        MenuBarExtra {
            MenuBarMenu().environmentObject(agent)
        } label: {
            MenuBarLabel()
        }
        .menuBarExtraStyle(.menu)

        // A regular Dock app since 2026-12-02 (owner: open it from the Dock); a Dock click with
        // the window closed opens it (AppDelegate).
        Window("Albion Gathering Companion", id: "window") {
            WindowView()
                .environmentObject(agent)
                // no max: the title bar double-click (macOS zoom) then fills the screen, as in brain
                .frame(minWidth: 980, maxWidth: .infinity, minHeight: 640, maxHeight: .infinity)
        }
        .defaultSize(width: 1200, height: 800)
        .windowStyle(.hiddenTitleBar)
        .defaultLaunchBehavior(.suppressed)

        // the macOS Settings window (Cmd-,), not a page in the sidebar
        Settings {
            SettingsView()
                .environmentObject(agent)
                .frame(width: 560, height: 640)
                .tint(Theme.A.accent)
        }
    }
}

/// The menu bar leaf's menu: open the window, a one-line status, quit.
struct MenuBarMenu: View {
    @EnvironmentObject var agent: Agent
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("Open window") {
            openWindow(id: "window")
            NSApp.activate(ignoringOtherApps: true)
        }
        .keyboardShortcut("o")
        if let v = agent.view {
            let tasks = DailyTasks.list(v), hand = DailyTasks.handDone()
            Text("Today \(tasks.filter { DailyTasks.done($0, hand) }.count) / \(tasks.count)" + (v.zone.map { " · \($0.name)" } ?? ""))
        }
        if let w = agent.view?.warning { Text(w) }
        Divider()
        Button("Quit") { NSApp.terminate(nil) }.keyboardShortcut("q")
    }
}

/// The leaf in the menu bar. It lives as long as the app, so it also opens the window when the
/// Albion launcher or the game starts (Settings › Automation, default on).
struct MenuBarLabel: View {
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Image(systemName: "leaf")
            .onReceive(NSWorkspace.shared.notificationCenter.publisher(for: NSWorkspace.didLaunchApplicationNotification)) { n in
                let app = n.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication
                guard app?.bundleURL?.lastPathComponent == "Albion-Online.app",
                      UserDefaults.standard.object(forKey: "openWithAlbion") as? Bool ?? true else { return }
                // the game starting: land on Today, not wherever you left it
                UserDefaults.standard.set(WindowSection.today.rawValue, forKey: "section")
                openWindow(id: "window")
            }
            .onReceive(NotificationCenter.default.publisher(for: NotificationRouter.open)) { _ in
                openWindow(id: "window")
                NSApp.activate(ignoringOtherApps: true)
            }
    }
}

/// A Dock click while the window is closed opens it.
final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        if !hasVisibleWindows { NotificationCenter.default.post(name: NotificationRouter.open, object: nil) }
        return true
    }
}
