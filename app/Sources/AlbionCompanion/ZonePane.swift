import SwiftUI

/// Zone: the node being harvested, the map of your own harvests here, what the zone holds.
struct ZonePane: View {
    let view: GameView

    var body: some View {
        if let zone = view.zone {
            VStack(alignment: .leading, spacing: 16) {
                ZoneHeader(view: view)
                // the map first: the live cards below come and go and used to move it mid-drag
                if let m = view.map { MiniMap(map: m, height: 460, biome: zone.profile?.biome, zone: zone.id) }
                if let n = view.node { NodeCardView(node: n) }
                if let s = view.suggestion {
                    Text("Best here: T\(s.tier) \(Theme.resource(s.kind).lowercased()), \(formatted(s.price)) in \(s.city)")
                        .font(.headline).card(Theme.A.gold.opacity(0.5))
                }
                if let h = view.here_before { HistoryCard(summary: h) }
                if let rows = view.here_visits, !rows.isEmpty { VisitsCard(rows: rows) }
                if let p = zone.profile {
                    HStack(alignment: .top, spacing: 16) {
                        resources(p).frame(maxWidth: .infinity, alignment: .leading)
                        if let sp = p.spawns, !sp.isEmpty { SpawnTable(spawns: sp).frame(maxWidth: .infinity, alignment: .leading) }
                    }
                }
            }
        } else {
            Text("Zone unknown: change map once (after a long break the app cannot know where you are).").foregroundStyle(Theme.A.muted)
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
            if let z = view.zone, z.profile != nil { ZoneMarkButtons(id: z.id, name: z.name) }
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

/// Each entry into this zone: when, how long, what the harvest was worth (owner, 2026-12-01).
struct VisitsCard: View {
    let rows: [GameView.VisitRow]
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionTitle(text: "Your visits here")
            Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 6) {
                GridRow {
                    ForEach(["Entered", "Time", "Gathered", "Worth", "Per hour"], id: \.self) {
                        Text($0).font(.caption.weight(.semibold)).foregroundStyle(Theme.A.muted)
                    }
                }
                ForEach(rows, id: \.self) { r in
                    GridRow {
                        Text(r.live ? "now" : Date(timeIntervalSince1970: TimeInterval(r.from)).formatted(.dateTime.weekday(.abbreviated).hour().minute()))
                            .foregroundStyle(r.live ? Theme.A.gold : Theme.A.ink)
                        Text("\(r.seconds / 60) min").monospacedDigit()
                        Text(formatted(r.units)).monospacedDigit().foregroundStyle(Theme.A.muted)
                        Text(r.value.map(formatted) ?? "–").monospacedDigit()
                        Text(r.per_hour.map { compact($0) + "/h" } ?? "–").monospacedDigit().foregroundStyle(Theme.silver)
                    }
                    .font(.caption)
                }
            }
            Text("From entering the zone to leaving it, the harvest at today's best royal-city price. Last 12 visits.")
                .font(.caption).foregroundStyle(Theme.A.muted)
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

/// Zones you mark by hand (owner, 2026-11-28): chill (resources, few mobs: gather with half an
/// eye on the game) wears a white box; danger (mobs or players that hurt) a red one and goes to
/// the end of the zone suggestions. A zone is one or the other. Stored as id -> name.
struct ZoneMark {
    let key: String
    let label: String
    let off: String
    let icon: String
    let color: Color
    let help: String

    static let chill = ZoneMark(key: "chillZones", label: "Chill zone", off: "Mark as chill", icon: "cup.and.saucer",
                                color: .white, help: "A place with resources where few mobs bother you: gather here with half an eye on the game.")
    static let danger = ZoneMark(key: "dangerZones", label: "Danger zone", off: "Mark as danger", icon: "exclamationmark.triangle",
                                 color: Theme.A.bad, help: "Mobs or players made this zone hurt: it goes to the end of the suggestions.")

    var all: [String: String] {
        guard let d = UserDefaults.standard.data(forKey: key) else { return [:] }
        return (try? JSONDecoder().decode([String: String].self, from: d)) ?? [:]
    }
    func set(_ a: [String: String]) { UserDefaults.standard.set(try? JSONEncoder().encode(a), forKey: key) }
    func toggle(_ id: String, _ name: String) {
        var a = all
        if a[id] == nil {
            a[id] = name
            let other = key == ZoneMark.chill.key ? ZoneMark.danger : ZoneMark.chill
            var o = other.all; o[id] = nil; other.set(o)
        } else { a[id] = nil }
        set(a)
    }
    /// The mark a zone has, if any.
    static func of(_ id: String) -> ZoneMark? {
        chill.all[id] != nil ? chill : danger.all[id] != nil ? danger : nil
    }
}

/// The two mark buttons on the Zone page; the marked one wears its colour.
struct ZoneMarkButtons: View {
    let id: String
    let name: String
    @State private var mark: String?
    var body: some View {
        HStack(spacing: 6) {
            ForEach([ZoneMark.chill, ZoneMark.danger], id: \.key) { m in
                let on = mark == m.key
                Button {
                    m.toggle(id, name); mark = ZoneMark.of(id)?.key
                } label: {
                    Label(m.key == ZoneMark.chill.key ? "Chill" : "Danger", systemImage: on ? m.icon + ".fill" : m.icon)
                        .foregroundStyle(on && m.key == ZoneMark.danger.key ? m.color : Theme.A.ink)
                }
                .buttonStyle(.bordered).controlSize(.small)
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(on ? (m.key == ZoneMark.chill.key ? Theme.A.ink.opacity(0.35) : m.color) : .clear, lineWidth: 1.5))
                .background(on ? m.color.opacity(m.key == ZoneMark.chill.key ? 0.9 : 0.12) : .clear, in: RoundedRectangle(cornerRadius: 6))
                .help(m.help)
            }
        }
        .onAppear { mark = ZoneMark.of(id)?.key }
        .onChange(of: id) { _, n in mark = ZoneMark.of(n)?.key }
    }
}

/// Today: your chill zones, and blue zones nearby that could be (players cannot attack there).
struct ChillCard: View {
    let view: GameView
    var body: some View {
        let mine = ZoneMark.chill.all, bad = ZoneMark.danger.all
        let more = (view.chill_candidates ?? []).filter { mine[$0.id] == nil && bad[$0.id] == nil }
        if !mine.isEmpty || !more.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionTitle(text: "Chill zones")
                    .help("Yours are marked on the Zone page. Candidates: blue zones within 6 map changes whose main resource is what you gather; mob pressure is not measured yet.")
                FlowLayout(spacing: 8) {
                    ForEach(mine.sorted { $0.value < $1.value }, id: \.key) { _, name in
                        Label(name, systemImage: "cup.and.saucer.fill").font(.subheadline.weight(.semibold))
                            .padding(.horizontal, 10).padding(.vertical, 5)
                            .background(Color.white, in: Capsule()).overlay(Capsule().stroke(Theme.A.ink.opacity(0.35), lineWidth: 1.5))
                    }
                    ForEach(more, id: \.self) { z in
                        Button { showRoute(to: z.id) } label: {
                            HStack(spacing: 4) {
                                TierBadge(tier: z.tier)
                                Text(z.name).font(.subheadline)
                                Text(z.hops == 0 ? "here" : "\(z.hops) away").font(.caption).foregroundStyle(Theme.A.muted)
                            }
                            .padding(.horizontal, 10).padding(.vertical, 5)
                            .overlay(Capsule().stroke(Theme.A.edge))
                            .contentShape(Capsule())
                        }
                        .buttonStyle(.plain).help("Click: route there on the World map.")
                    }
                }
            }
        }
    }
}
