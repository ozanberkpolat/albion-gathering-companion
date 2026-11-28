import SwiftUI

/// The app window, the only surface since 2026-11-27 (menu bar panel and overlay removed):
/// sidebar with five sections and Settings.
enum WindowSection: String, CaseIterable, Identifiable {
    case today, zone, map, earnings, guide, settings
    var id: String { rawValue }
    var title: String {
        switch self {
        case .today: "Today"
        case .zone: "Zone"
        case .map: "Map"
        case .earnings: "Earnings"
        case .guide: "Guide"
        case .settings: "Settings"
        }
    }
    var icon: String {
        switch self {
        case .today: "sun.max"
        case .zone: "map"
        case .map: "globe.europe.africa"
        case .earnings: "chart.line.uptrend.xyaxis"
        case .guide: "book"
        case .settings: "gearshape"
        }
    }
}

struct WindowView: View {
    @EnvironmentObject var agent: Agent
    @ObservedObject private var updater = Updater.shared
    @AppStorage("section") private var section: WindowSection = .today
    @State private var window: NSWindow?
    static let shown: [WindowSection] = [.today, .zone, .map, .earnings, .guide]

    var body: some View {
        HStack(spacing: 0) {
            sidebar
            // the sidebar draws its own gold trim edge
            detail
        }
        .background(Theme.A.bg)
        .foregroundStyle(Theme.A.ink)
        .tint(Theme.A.accent)
        .preferredColorScheme(.light)
        .background(WindowGrabber { w in
            // the window is made while the app is an accessory (LSUIElement): macOS then leaves
            // it out of full screen, so the green button only zooms. Opt it in.
            w.collectionBehavior.insert(.fullScreenPrimary)
            window = w
            TopDoubleClick.install()
        })
    }

    private var sidebar: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("Gathering Companion").font(Theme.A.title(16)).foregroundStyle(Theme.A.trim)
                .padding(.horizontal, 12).padding(.top, 8).padding(.bottom, 16)
            ForEach(Array(Self.shown.enumerated()), id: \.element) { i, s in
                navButton(s).keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: .command)
            }
            Spacer()
            if let v = updater.available {
                Button { updater.update() } label: {
                    Label("Update to \(v)", systemImage: "arrow.down.circle.fill")
                        .font(.callout.weight(.semibold)).foregroundStyle(Theme.A.trim)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 12).padding(.vertical, 8)
                        .background(Theme.A.frameSel, in: RoundedRectangle(cornerRadius: 6))
                        .overlay(RoundedRectangle(cornerRadius: 6).stroke(Theme.A.trim.opacity(0.6)))
                }
                .buttonStyle(.plain)
                .help("Opens Terminal and runs the installer: downloads, builds and reinstalls the app.")
                .padding(.bottom, 6)
            }
            status
            navButton(.settings).keyboardShortcut(",", modifiers: .command)
            Button { window?.toggleFullScreen(nil) } label: {
                HStack(spacing: 10) {
                    Image(systemName: "arrow.up.left.and.arrow.down.right").frame(width: 18)
                    Text("Full screen")
                    Spacer()
                    Text("⌃⌘F").font(.caption).foregroundStyle(Theme.A.frameMuted.opacity(0.7))
                }
                .foregroundStyle(Theme.A.frameMuted)
                .padding(.horizontal, 12).padding(.vertical, 8)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .keyboardShortcut("f", modifiers: [.control, .command])
        }
        .padding(.horizontal, 10).padding(.vertical, 12)
        .frame(width: 200)
        .frame(maxHeight: .infinity)
        .background(Theme.A.sidebar)
        .overlay(alignment: .trailing) { Rectangle().fill(Theme.A.trim.opacity(0.5)).frame(width: 1) }
    }

    private func navButton(_ s: WindowSection) -> some View {
        Button { section = s } label: {
            HStack(spacing: 10) {
                Image(systemName: s.icon).frame(width: 18)
                Text(s.title)
                Spacer()
            }
            .fontWeight(section == s ? .semibold : .regular)
            .foregroundStyle(section == s ? Theme.A.trim : Theme.A.frameInk)
            .padding(.horizontal, 12).padding(.vertical, 8)
            .background(section == s ? Theme.A.frameSel : .clear, in: RoundedRectangle(cornerRadius: 6))
            .overlay(RoundedRectangle(cornerRadius: 6).stroke(section == s ? Theme.A.trim.opacity(0.5) : .clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// Capture state, the one thing a user must know when nothing shows up.
    private var status: some View {
        let live = agent.view?.capture == "live" || agent.view?.capture == "replay"
        return HStack(spacing: 6) {
            Circle().fill(live ? Theme.A.good : Theme.A.bad).frame(width: 7, height: 7)
            Text(live ? "Capturing" : "Capture off").font(.caption).foregroundStyle(Theme.A.frameMuted)
        }
        .padding(.horizontal, 12).padding(.bottom, 8)
        .help(live ? "Reading the game's traffic." : "Install the capture helper: sudo sh scripts/install-capture.sh")
    }

    @ViewBuilder private var detail: some View {
        if section == .settings {
            SettingsView().frame(maxWidth: .infinity, maxHeight: .infinity)
        } else if section == .map, let v = agent.view {
            // the map fills the window, so no scroll view around it
            VStack(alignment: .leading, spacing: 20) {
                if let problem = agent.problem { notice(problem) }
                if !v.tracking { notice("Your character is not known yet: change map, or gather or loot once.") }
                WorldMapPane(view: v)
            }
            .padding(.horizontal, 28).padding(.vertical, 22)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        } else {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    if let problem = agent.problem { notice(problem) }
                    if let v = agent.view {
                        if !v.tracking { notice("Your character is not known yet: change map, or gather or loot once.") }
                        if let w = v.warning { notice(w) }
                        switch section {
                        case .today:
                            if v.zone != nil { ZoneHeader(view: v) }
                            DailyPane(view: v)
                            RouteCard(view: v)
                            if Profile.current.style == "chill" { ChillCard(view: v) }
                            GatherZones(view: v)
                            GuideNow(view: v)
                            UnlocksCard(view: v)
                        case .zone: ZonePane(view: v)
                        case .map: WorldMapPane(view: v)
                        case .earnings: EarningsPane(view: v, restart: agent.restartSession)
                        case .guide: GuidePane(view: v)
                        case .settings: EmptyView()
                        }
                    } else {
                        Text("Starting…").foregroundStyle(Theme.A.muted)
                    }
                }
                .padding(.horizontal, 28).padding(.vertical, 22)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    private func notice(_ text: String) -> some View {
        Text(text).font(.callout).card(Theme.A.gold.opacity(0.6), padding: 10)
    }
}

/// Bank and haul style, on a bonus day: the walk between home and the resource's bonus city,
/// safe (blue only) and, when shorter, fast (through yellow; red only if your risk allows it).
struct RouteCard: View {
    let view: GameView
    var body: some View {
        if Profile.current.style == "haul", DailyTasks.lymhurstDay, let w = view.walk {
            VStack(alignment: .leading, spacing: 10) {
                SectionTitle(text: "Route to \(w.to)")
                if let s = w.safe { leg("Safe", s, w.to, Theme.safety("blue").color, "all blue, no full loot") }
                if let f = w.fast {
                    let risky = Set(f.steps.map(\.safety)).contains("red") ? "through red: full loot" : "through yellow: flagged players can attack, no full loot"
                    leg("Fast", f, w.to, Theme.safety("yellow").color, risky)
                }
                if let h = haulLine(view.bank_kg) { Text(h).font(.caption).foregroundStyle(Theme.A.muted) }
            }
            .card(Theme.safety("blue").color.opacity(0.5))
        }
    }

    private func leg(_ name: String, _ l: GameView.Leg, _ to: String, _ color: Color, _ note: String) -> some View {
        let hops = l.steps.count - 1
        return VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(name).font(.headline).foregroundStyle(color)
                if let at = l.at {
                    Text(at == hops ? "You are in \(to)." : "\(at) of \(hops), next: \(l.next ?? "?")").font(.headline)
                } else {
                    Text("\(hops) zones, first: \(l.steps.dropFirst().first?.name ?? "?")").font(.headline)
                }
                Text(note).font(.caption).foregroundStyle(Theme.A.muted)
            }
            HStack(spacing: 3) {
                ForEach(Array(l.steps.enumerated()), id: \.offset) { i, s in
                    Capsule().fill(i <= (l.at ?? -1) ? color : Theme.safety(s.safety).color.opacity(s.safety == "city" ? 0.2 : 0.35)).frame(height: 5)
                        .help(s.name)
                }
            }
        }
    }
}

/// Hands the hosting NSWindow to SwiftUI once the view is in one.
struct WindowGrabber: NSViewRepresentable {
    let found: (NSWindow) -> Void
    func makeNSView(context: Context) -> NSView {
        let v = NSView()
        DispatchQueue.main.async { if let w = v.window { found(w) } }
        return v
    }
    func updateNSView(_ nsView: NSView, context: Context) {}
}

/// Double-click on the top strip of the app window (where a title bar would be) does what macOS
/// does on a title bar: the window fills the screen on the same desktop, and a second
/// double-click brings back its size (not a separate full-screen space; that
/// stays on the sidebar button and Ctrl-Cmd-F). Installed once for the app's life; only our
/// window (it opted into full screen) is touched. NSWindow.zoom is not used: for a SwiftUI
/// window it zooms to the content's ideal size, which here is the size it already has, so
/// nothing moved (owner, 2026-11-28). The frame is set by hand instead.
enum TopDoubleClick {
    private static var monitor: Any?
    private static var saved: NSRect?
    static func install() {
        guard monitor == nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { e in
            // ponytail: one log line per double-click so a "still does nothing" can be checked with `log show --predicate 'process == "AlbionCompanion"' --last 10m | grep TopDoubleClick`
            if e.clickCount == 2, let w = e.window { NSLog("TopDoubleClick y=%.0f h=%.0f fs=%d", e.locationInWindow.y, w.frame.height, w.collectionBehavior.contains(.fullScreenPrimary) ? 1 : 0) }
            guard e.clickCount == 2, let w = e.window, w.collectionBehavior.contains(.fullScreenPrimary),
                  !w.styleMask.contains(.fullScreen), e.locationInWindow.y > w.frame.height - 36 else { return e }
            toggle(w)
            return nil
        }
    }

    static func toggle(_ w: NSWindow) {
        guard let screen = w.screen?.visibleFrame else { return }
        let filled = abs(w.frame.width - screen.width) < 4 && abs(w.frame.height - screen.height) < 4
        if filled, let s = saved {
            w.setFrame(s, display: true, animate: true)
            saved = nil
        } else {
            saved = w.frame
            w.setFrame(screen, display: true, animate: true)
        }
    }
}

/// Where to gather your resource: zones whose main resource it is, within your risk limit.
struct GatherZones: View {
    let view: GameView
    var body: some View {
        if let a = view.advice, !a.zones.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionTitle(text: "Where to gather \(Profile.current.noun)")
                    .help("Zones whose main resource is yours, within your risk limit (Settings), nearest first. From the game files.")
                HStack(spacing: 8) {
                    // danger zones last
                    ForEach(a.zones.sorted { (ZoneMark.of($0.id)?.key == ZoneMark.danger.key ? 1 : 0) < (ZoneMark.of($1.id)?.key == ZoneMark.danger.key ? 1 : 0) }, id: \.self) { z in
                        let mark = ZoneMark.of(z.id)
                        let chill = mark?.key == ZoneMark.chill.key, danger = mark?.key == ZoneMark.danger.key
                        HStack(spacing: 4) {
                            TierBadge(tier: z.tier)
                            if let mark { Image(systemName: mark.icon + ".fill").font(.caption).foregroundStyle(danger ? mark.color : Theme.A.ink) }
                            Text(z.name).font(.subheadline)
                            Text(z.hops == 0 ? "here" : "\(z.hops) away").font(.caption).foregroundStyle(Theme.A.muted)
                        }
                        .padding(.horizontal, 10).padding(.vertical, 5)
                        .background(chill ? Color.white : danger ? Theme.A.bad.opacity(0.1) : .clear, in: Capsule())
                        .overlay(Capsule().stroke(chill ? Theme.A.ink.opacity(0.35) : danger ? Theme.A.bad : Theme.A.edge, lineWidth: mark == nil ? 1 : 1.5))
                        .help(mark?.label ?? "")
                    }
                }
            }
        }
    }
}
