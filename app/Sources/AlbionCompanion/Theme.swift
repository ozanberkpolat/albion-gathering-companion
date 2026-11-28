import SwiftUI

/// One look for the whole app, in the spirit of Albion's own windows (2026-11-27):
/// parchment panels with brown ink, a dark wooden sidebar with gold trim, Cinzel titles (SIL OFL,
/// bundled in app/fonts; never the game's own fonts or art). Colour carries meaning only: tier,
/// zone safety, fame, silver. The palette lives in `Theme.A`: a restyle changes values here.
enum Theme {
    static func tier(_ t: Int?) -> Color {
        switch t ?? 0 {
        case 2: return Color(red: 0.42, green: 0.43, blue: 0.46)
        case 3: return Color(red: 0.25, green: 0.56, blue: 0.29)
        case 4: return Color(red: 0.18, green: 0.44, blue: 0.84)
        case 5: return Color(red: 0.80, green: 0.22, blue: 0.20)
        case 6: return Color(red: 0.88, green: 0.48, blue: 0.13)
        case 7: return Color(red: 0.86, green: 0.70, blue: 0.10)
        case 8: return Color(red: 0.90, green: 0.90, blue: 0.92)
        default: return Color(red: 0.35, green: 0.36, blue: 0.39)
        }
    }

    /// Zone safety: short name and colour.
    static func safety(_ s: String) -> (name: String, color: Color) {
        switch s {
        case "blue": return ("Blue zone", Color(red: 0.18, green: 0.42, blue: 0.72))
        case "yellow": return ("Yellow zone", Color(red: 0.64, green: 0.48, blue: 0.0))
        case "red": return ("Red zone", Color(red: 0.70, green: 0.15, blue: 0.12))
        case "black": return ("Black zone", Color(red: 0.15, green: 0.13, blue: 0.12))
        default: return (s.capitalized, A.muted)
        }
    }

    static let fame = Color(red: 0.36, green: 0.24, blue: 0.59)
    static let silver = Color(red: 0.55, green: 0.38, blue: 0.06)
    static let warning = Color(red: 0.85, green: 0.45, blue: 0.10)

    /// The palette (the app window is the only surface).
    enum A {
        // parchment (the page and its cards)
        static let bg = Color(red: 0.886, green: 0.820, blue: 0.682)      // #E2D1AE
        static let card = Color(red: 0.949, green: 0.906, blue: 0.808)    // #F2E7CE
        static let edge = Color(red: 0.663, green: 0.553, blue: 0.392)    // #A98D64
        static let ink = Color(red: 0.231, green: 0.165, blue: 0.098)     // #3B2A19
        static let muted = Color(red: 0.455, green: 0.365, blue: 0.255)   // #745D41
        static let gold = Color(red: 0.522, green: 0.333, blue: 0.098)    // #855519 bronze titles
        static let good = Color(red: 0.180, green: 0.459, blue: 0.196)
        static let bad = Color(red: 0.667, green: 0.141, blue: 0.118)
        static let accent = Color(red: 0.620, green: 0.169, blue: 0.145)  // the game's red buttons
        // the dark wooden frame (sidebar)
        static let sidebar = Color(red: 0.165, green: 0.125, blue: 0.094) // #2A2018
        static let trim = Color(red: 0.851, green: 0.702, blue: 0.416)    // #D9B36A
        static let frameInk = Color(red: 0.929, green: 0.871, blue: 0.761)
        static let frameMuted = Color(red: 0.690, green: 0.612, blue: 0.494)
        static let frameSel = Color(red: 0.290, green: 0.224, blue: 0.161)
        static func title(_ size: CGFloat) -> Font { .custom("Cinzel", size: size).weight(.bold) }
    }

    static func resource(_ kind: String) -> String {
        ["fiber": "Fiber", "wood": "Wood", "hide": "Hide", "ore": "Ore", "rock": "Stone",
         "mobcamp": "Mob camp", "roamingmob": "Roaming mob"][kind] ?? kind.capitalized
    }

    static func biome(_ b: String) -> String { b.capitalized }
}

extension View {
    /// The one card surface.
    func card(_ accent: Color? = nil, padding: CGFloat = 14) -> some View {
        self.padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Theme.A.card, in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).stroke(accent ?? Theme.A.edge))
    }
}

/// A list inside one card (rows carry their own padding).
struct Card<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        VStack(spacing: 0) { content }.card(padding: 0)
    }
}

struct Row<Leading: View, Trailing: View>: View {
    @ViewBuilder var leading: Leading
    @ViewBuilder var trailing: Trailing
    var body: some View {
        HStack { leading; Spacer(); trailing }
            .padding(.horizontal, 12).padding(.vertical, 8)
    }
}

/// Small caps section label.
struct SectionTitle: View {
    let text: String
    var body: some View {
        Text(text.uppercased()).font(.custom("Cinzel", size: 13).weight(.bold)).foregroundStyle(Theme.A.gold).tracking(1.2)
    }
}

/// Small label + big number.
struct StatTile: View {
    let label: String
    let value: String
    var color: Color = Theme.A.ink
    var note: String? = nil
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label.uppercased()).font(.caption.weight(.semibold)).tracking(0.8).foregroundStyle(Theme.A.muted)
            Text(value).font(.title.bold()).monospacedDigit().foregroundStyle(color)
            if let note { Text(note).font(.caption).foregroundStyle(Theme.A.muted) }
        }
        .card()
    }
}

/// "T3" badge in the tier's colour.
struct TierBadge: View {
    let tier: Int?
    /// 1-4: an enchant mark in the app's own enchant colours (.1 green .2 blue .3 purple .4 gold).
    var enchant: Int = 0
    var body: some View {
        Text(tier.map { "T\($0)" + (enchant > 0 ? ".\(enchant)" : "") } ?? "?")
            .font(.system(size: 10, weight: .bold))
            // dark text on the light tiers (T6 orange, T7 yellow, T8 white): white was 2:1 there
            .foregroundStyle((tier ?? 0) >= 6 ? .black : .white)
            .padding(.horizontal, 5).padding(.vertical, 1)
            .background(Theme.tier(tier), in: RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(enchant > 0 ? MiniMap.enchantColor(enchant) : .black.opacity(tier == 8 ? 0.35 : 0), lineWidth: enchant > 0 ? 2 : 1))
    }
}

func formatted(_ n: Int) -> String { n.formatted(.number) }

/// Registers the bundled Cinzel font for this process (once, at launch).
func registerFonts() {
    guard let dir = Bundle.main.resourceURL?.appendingPathComponent("fonts"),
          let files = try? FileManager.default.contentsOfDirectory(at: dir, includingPropertiesForKeys: nil) else { return }
    for f in files where f.pathExtension == "ttf" {
        CTFontManagerRegisterFontsForURL(f as CFURL, .process, nil)
    }
}

func compact(_ n: Int) -> String {
    let a = abs(n), sign = n < 0 ? "-" : ""
    if a >= 1_000_000 { return sign + String(format: "%.1fM", Double(a) / 1_000_000) }
    return a >= 1000 ? sign + String(format: "%.1fk", Double(a) / 1000) : "\(n)"
}

/// "+12.3k" / "-4.1k".
func signed(_ n: Int) -> String { (n >= 0 ? "+" : "") + compact(n) }

/// "T4_FIBER_LEVEL1@1" -> "fiber".
func rawKind(_ id: String) -> String {
    id.split(separator: "_").dropFirst().first.map { $0.lowercased() } ?? id
}

/// An on/off chip in the app's colours (the system button toggle draws macOS blue).
struct ChipToggleStyle: ToggleStyle {
    func makeBody(configuration c: Configuration) -> some View {
        Button { c.isOn.toggle() } label: {
            c.label.font(.caption.weight(.semibold))
                .padding(.horizontal, 8).padding(.vertical, 3)
                .foregroundStyle(c.isOn ? Color.white : Theme.A.ink)
                .background(c.isOn ? Theme.A.gold : Color.clear, in: Capsule())
                .overlay(Capsule().stroke(c.isOn ? Theme.A.gold : Theme.A.edge))
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }
}

/// Enchant level from a market id ("T4_FIBER_LEVEL1@1" -> 1).
func enchantOf(_ id: String) -> Int { id.split(separator: "@").last.flatMap { Int($0) } ?? 0 }
