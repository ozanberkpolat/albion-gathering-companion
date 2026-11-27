import SwiftUI

/// Zone: the node being harvested, the map of your own harvests here, what the zone holds.
struct ZonePane: View {
    let view: GameView

    var body: some View {
        if let zone = view.zone {
            VStack(alignment: .leading, spacing: 16) {
                ZoneHeader(view: view)
                if let n = view.node { NodeCardView(node: n) }
                if let s = view.suggestion {
                    Text("Best here: T\(s.tier) \(Theme.resource(s.kind).lowercased()), \(formatted(s.price)) in \(s.city)")
                        .font(.headline).card(Theme.A.gold.opacity(0.5))
                }
                if let h = view.here_before { HistoryCard(summary: h) }
                if let m = view.map { MiniMap(map: m, height: 460, biome: zone.profile?.biome) }
                if let p = zone.profile {
                    HStack(alignment: .top, spacing: 16) {
                        resources(p).frame(maxWidth: .infinity, alignment: .leading)
                        if let sp = p.spawns, !sp.isEmpty { SpawnTable(spawns: sp).frame(maxWidth: .infinity, alignment: .leading) }
                    }
                }
            }
        } else {
            Text("Zone unknown: change map once.").foregroundStyle(Theme.A.muted)
        }
    }

    private func resources(_ p: GameView.Profile) -> some View {
        let top = p.resources.map(\.amount).max() ?? 1
        return VStack(alignment: .leading, spacing: 6) {
            SectionTitle(text: "Resources").help("Abundance from the game files (medium-quality areas).")
            Card {
                ForEach(p.resources.sorted { $0.amount > $1.amount }, id: \.self) { r in
                    let share = Double(r.amount) / Double(max(top, 1))
                    Row {
                        HStack(spacing: 8) { TierBadge(tier: r.tier); Text(Theme.resource(r.kind)) }
                    } trailing: {
                        Text(share >= 0.66 ? "dense" : share >= 0.33 ? "medium" : "sparse")
                            .foregroundStyle(share >= 0.66 ? Theme.A.good : Theme.A.muted)
                    }
                }
            }
        }
    }
}

/// Zone name, tier, safety, biome.
struct ZoneHeader: View {
    let view: GameView
    var body: some View {
        HStack(alignment: .lastTextBaseline, spacing: 10) {
            Text(view.zone?.name ?? "Unknown").font(Theme.A.title(28))
            if let p = view.zone?.profile {
                let s = Theme.safety(p.safety)
                TierBadge(tier: p.tier)
                Text(s.name).font(.subheadline.weight(.semibold)).foregroundStyle(s.color)
                Text(Theme.biome(p.biome)).font(.subheadline).foregroundStyle(Theme.A.muted)
            }
            Spacer()
            if view.recording != nil { Text("● REC").font(.caption.bold()).foregroundStyle(Theme.A.bad) }
            if let z = view.zone, z.profile != nil { ChillToggle(id: z.id, name: z.name) }
        }
    }
}

/// "Last time in this zone", from earlier sessions.
struct HistoryCard: View {
    let summary: GameView.ZoneSummary
    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                SectionTitle(text: "Here before")
                Text(zoneLine(summary)).font(.caption).foregroundStyle(Theme.A.muted)
            }
            Spacer()
            if let ph = summary.silver_per_hour {
                Text("~\(compact(ph))/h").font(.title3.bold()).foregroundStyle(Theme.silver)
            }
        }
        .card()
    }
}

func zoneLine(_ z: GameView.ZoneSummary) -> String {
    var parts = ["\(z.visits) sessions", "\(z.seconds / 60) min"]
    if !z.gathered.isEmpty { parts.append(z.gathered.prefix(3).map { "\($0.count) \($0.name)" }.joined(separator: ", ")) }
    return parts.joined(separator: " · ")
}

/// The node being harvested: what it is, charges left, what is left in it.
struct NodeCardView: View {
    let node: GameView.Node
    var body: some View {
        HStack(spacing: 10) {
            TierBadge(tier: node.tier)
            VStack(alignment: .leading, spacing: 2) {
                Text(nodeTitle(node)).font(.headline)
                Text(nodeDetail(node)).font(.caption).foregroundStyle(Theme.A.muted)
            }
            Spacer()
            Text(node.charges > 0 ? "\(node.charges) charges" : "empty").font(.headline)
                .foregroundStyle(node.charges > 0 ? Theme.A.ink : Theme.A.muted)
        }
        .card(Theme.tier(node.tier).opacity(0.7))
    }
}

func nodeTitle(_ n: GameView.Node) -> String {
    Theme.resource(n.kind) + (n.enchant > 0 ? " .\(n.enchant)" : "") + (n.name.map { " (\($0))" } ?? "")
}

func nodeDetail(_ n: GameView.Node) -> String {
    var parts: [String] = []
    if let u = n.units_left, n.charges > 0 { parts.append("~\(u) left") }
    if let v = n.value_left, n.charges > 0 { parts.append("≈ \(formatted(v)) silver") }
    if let c = n.city, let p = n.price { parts.append("best \(c) \(formatted(p))") }
    return parts.joined(separator: " · ")
}

/// The zone type's spawn table from the game files, per kind and tier. Static design data (the
/// same for every zone of this type), never live node counts: no radar.
struct SpawnTable: View {
    let spawns: [GameView.Spawn]
    static let order = ["fiber", "wood", "hide", "ore", "rock", "mobcamp", "roamingmob"]
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionTitle(text: "Spawn points").help("Spawn points this zone type defines in the game files (all quality bands). Not a live count.")
            Card {
                ForEach(Self.order.filter { k in spawns.contains { $0.kind == k } }, id: \.self) { kind in
                    Row {
                        Text(Theme.resource(kind))
                    } trailing: {
                        HStack(spacing: 10) {
                            ForEach(tiers(kind), id: \.0) { t, n in
                                HStack(spacing: 4) { TierBadge(tier: t); Text(formatted(n)).monospacedDigit() }
                            }
                        }
                    }
                }
            }
        }
    }
    func tiers(_ kind: String) -> [(Int, Int)] {
        Dictionary(grouping: spawns.filter { $0.kind == kind }, by: \.tier)
            .map { ($0.key, $0.value.reduce(0) { $0 + $1.amount }) }
            .sorted { $0.0 > $1.0 }
    }
}

/// Chill zones: places with resources where you can gather with half an eye on the game (few
/// mobs bother you). Marked by hand (2026-11-27); stored as id -> name.
enum ChillZones {
    static let key = "chillZones"
    /// Chill zones wear a blue box everywhere they show (owner, 2026-11-28).
    static let blue = Theme.safety("blue").color
    static var all: [String: String] {
        get {
            guard let d = UserDefaults.standard.data(forKey: key) else { return [:] }
            return (try? JSONDecoder().decode([String: String].self, from: d)) ?? [:]
        }
        set { UserDefaults.standard.set(try? JSONEncoder().encode(newValue), forKey: key) }
    }
    static func toggle(_ id: String, _ name: String) {
        var a = all
        if a[id] == nil { a[id] = name } else { a[id] = nil }
        all = a
    }
}

struct ChillToggle: View {
    let id: String
    let name: String
    @State private var on = false
    var body: some View {
        Button {
            ChillZones.toggle(id, name); on = ChillZones.all[id] != nil
        } label: {
            Label(on ? "Chill zone" : "Mark as chill", systemImage: on ? "cup.and.saucer.fill" : "cup.and.saucer")
        }
        .buttonStyle(.bordered).controlSize(.small)
        .tint(on ? ChillZones.blue : nil)
        .overlay(RoundedRectangle(cornerRadius: 6).stroke(on ? ChillZones.blue : .clear, lineWidth: 1.5))
        .help("A place with resources where few mobs bother you: gather here with half an eye on the game.")
        .onAppear { on = ChillZones.all[id] != nil }
        .onChange(of: id) { _, n in on = ChillZones.all[n] != nil }
    }
}

/// Today: your chill zones, and blue zones nearby that could be (players cannot attack there).
struct ChillCard: View {
    let view: GameView
    var body: some View {
        let mine = ChillZones.all
        let more = (view.chill_candidates ?? []).filter { mine[$0.id] == nil }
        if !mine.isEmpty || !more.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionTitle(text: "Chill zones")
                    .help("Yours are marked on the Zone page. Candidates: blue zones within 6 map changes whose main resource is what you gather; mob pressure is not measured yet.")
                HStack(spacing: 8) {
                    ForEach(mine.sorted { $0.value < $1.value }, id: \.key) { _, name in
                        Label(name, systemImage: "cup.and.saucer.fill").font(.subheadline.weight(.semibold))
                            .padding(.horizontal, 10).padding(.vertical, 5)
                            .foregroundStyle(ChillZones.blue)
                            .background(ChillZones.blue.opacity(0.12), in: Capsule()).overlay(Capsule().stroke(ChillZones.blue, lineWidth: 1.5))
                    }
                    ForEach(more, id: \.self) { z in
                        HStack(spacing: 4) {
                            TierBadge(tier: z.tier)
                            Text(z.name).font(.subheadline)
                            Text(z.hops == 0 ? "here" : "\(z.hops) away").font(.caption).foregroundStyle(Theme.A.muted)
                        }
                        .padding(.horizontal, 10).padding(.vertical, 5)
                        .overlay(Capsule().stroke(Theme.A.edge))
                    }
                }
            }
        }
    }
}
