import SwiftUI

/// The guide's content: money-making methods, tactics and a tier plan researched from public
/// sources (data/guide.json, rewritten by Claude on request). Bundled, never fetched at runtime:
/// a remote file changing the app is what we rejected AFM for.
struct Guide: Decodable {
    let updated: String
    let methods: [Method]
    let tactics: [Tactic]
    let ladder: [Step]?
    let ladder_note: String?

    /// Tier plan by money: the step whose capital the wallet has reached is "you are here".
    struct Step: Decodable, Hashable { let capital: Int; let title: String; let tier: String; let `do`: [String]; let gain: String }

    struct Method: Decodable, Hashable, Identifiable {
        let id: String
        let name: String
        let category: String
        let steps: [String]
        let premium: Bool?
        let min_tier: Int?
        let zone: String // blue | yellow | red | black | city | island | any
        let solo: Bool
        let silver: String
        let fame: String?
        let risk: String
        let meta: String
        let fit: String // high | medium | low
        let why: String
        let sources: [Source]
    }
    struct Source: Decodable, Hashable { let title: String; let url: String; let date: String }
    struct Tactic: Decodable, Hashable { let text: String; let source: String? }

    static let shared: Guide? = {
        guard let url = Bundle.main.resourceURL?.appendingPathComponent("data/guide.json"),
              let data = try? Data(contentsOf: url) else { return nil }
        return try? JSONDecoder().decode(Guide.self, from: data)
    }()
}

/// What to do next, from your own live data (on the Today page).
struct GuideNow: View {
    let view: GameView

    private var advice: [(String, String)] {
        var out: [(String, String)] = []
        if let p = view.premium_info, p.active, let d = p.days_left, d <= 3 {
            out.append(("Premium ends in \(d) days", "Without it: no +50% gathering, 8% tax, no daily focus."))
        }
        // the bag: refine with focus when it beats every plain path
        if view.premium_info?.active == true {
            let best = view.plans.compactMap { pl -> (GameView.Plan, GameView.Path)? in
                let f = pl.paths.filter { $0.kind.hasSuffix("focus") }.max { $0.net < $1.net }
                let plain = pl.paths.filter { !$0.kind.hasSuffix("focus") }.map(\.net).max() ?? 0
                return f.flatMap { $0.net > plain ? (pl, $0) : nil }
            }.max { $0.1.net < $1.1.net }
            if let (pl, p) = best {
                out.append(("Refine your \(pl.item) with focus", "\(pathTitle(p)): \(signed(p.net))"))
            }
        }
        // a higher tier of what you gather spawns right here
        if let prof = view.zone?.profile {
            let mine = Dictionary(view.gathered.compactMap { i -> (String, Int)? in
                let k = rawKind(i.id)
                guard let t = i.tier, ["fiber", "wood", "hide", "ore", "rock"].contains(k) else { return nil }
                return (k, t)
            }, uniquingKeysWith: max)
            for (k, t) in mine {
                if let up = (prof.spawns ?? []).filter({ $0.kind == k && $0.tier > t }).map(\.tier).max() {
                    out.append(("T\(up) \(Theme.resource(k).lowercased()) spawns here", "You gather T\(t); a tier up is usually worth 2 to 4 times as much."))
                    break
                }
            }
        }
        return out
    }

    var body: some View {
        if !advice.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionTitle(text: "Next")
                ForEach(Array(advice.enumerated()), id: \.offset) { i, a in
                    NumberedStep(n: i + 1, title: a.0, detail: a.1)
                }
            }
        }
    }
}

/// Numbered card: one step of a plan.
struct NumberedStep: View {
    let n: Int
    let title: String
    let detail: String
    var value: String? = nil
    var valueColor: Color = Theme.A.good
    var body: some View {
        HStack(spacing: 12) {
            Text("\(n)").font(.headline).foregroundStyle(Theme.A.gold)
                .frame(width: 28, height: 28).background(Theme.A.gold.opacity(0.16), in: Circle())
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.headline)
                Text(detail).font(.caption).foregroundStyle(Theme.A.muted)
            }
            Spacer()
            if let value { Text(value).font(.title3.bold()).monospacedDigit().foregroundStyle(valueColor) }
        }
        .card(padding: 12)
    }
}

/// Guide: where you stand on the tier plan, today's focus plan, then (folded) every method and
/// tactic.
struct GuidePane: View {
    let view: GameView
    @State private var open: Set<String> = []

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            UnlocksCard(view: view)
            if let rungs = view.advice?.ladder, !rungs.isEmpty { ladder(rungs) }
            focusPlan
            if let g = Guide.shared {
                DisclosureGroup("All methods and tactics (\(g.methods.count + g.tactics.count))") {
                    VStack(alignment: .leading, spacing: 18) {
                        methods(g)
                        tactics(g)
                    }
                    .padding(.top, 8)
                }
                .font(.headline)
            }
        }
    }

    // MARK: tier plan

    /// Tier ladder from live prices: what a full 30,000 focus of buy, refine with focus and sell
    /// needs and brings, per tier of your resource. The highest tier your wallet covers is
    /// "you are here".
    private func ladder(_ rungs: [GameView.Rung]) -> some View {
        let wallet = knownWallet(view)
        let here = rungs.filter { $0.toBuy(view) <= wallet && $0.gain > 0 }.last?.tier
        // above it: the tier whose raw you mostly own already (bank + bag), with the silver still missing
        let yours = rungs.filter { $0.gain > 0 && $0.tier > (here ?? 0) && owned($0) * 2 >= $0.raw_needed }.last?.tier
        return VStack(alignment: .leading, spacing: 8) {
            SectionTitle(text: view.premium == false ? "Refining ladder (500 crafts, no focus)" : "Refining ladder (30,000 focus)")
                .help("Buy the raw in \(view.advice?.bonus_city ?? "the bonus city"), refine with focus there, sell there; fees included. Live prices. Your wallet: \(compact(wallet)) (last seen); fiber in your bank and bag is taken off; open sell orders are not counted.")
            Text(view.refine_max.map { "Your Destiny Board opens refining up to T\($0): higher tiers are left out." } ?? "Change map once so the game sends your Destiny Board; until then every tier is shown.")
                .font(.caption).foregroundStyle(Theme.A.muted)
            Card {
                ForEach(rungs, id: \.self) { r in
                    Row {
                        HStack(spacing: 8) {
                            TierBadge(tier: r.tier)
                            Text(r.refined)
                            if r.tier == yours {
                                Text("YOUR FIBER: \(compact(r.toBuy(view) - wallet)) SILVER TO GO").font(.caption2.bold()).foregroundStyle(.white)
                                    .padding(.horizontal, 6).padding(.vertical, 2).background(Theme.A.gold, in: RoundedRectangle(cornerRadius: 4))
                            }
                            if r.tier == here {
                                Text("YOU ARE HERE").font(.caption2.bold()).foregroundStyle(.white)
                                    .padding(.horizontal, 6).padding(.vertical, 2).background(Theme.A.good, in: RoundedRectangle(cornerRadius: 4))
                            }
                        }
                    } trailing: {
                        Text(r.toBuy(view) < r.capital ? "needs \(compact(r.toBuy(view))) more" : "needs \(compact(r.capital))").font(.caption).foregroundStyle(Theme.A.muted)
                        Text(signed(r.gain)).font(.headline).foregroundStyle(r.gain > 0 ? Theme.A.good : Theme.A.bad).frame(width: 70, alignment: .trailing)
                    }
                    .opacity(r.toBuy(view) > wallet ? 0.55 : 1)
                }
            }
        }
    }

    private func owned(_ r: GameView.Rung) -> Int {
        ((view.bank ?? []) + (view.inventory ?? [])).filter { $0.id == r.raw }.reduce(0) { $0 + $1.count }
    }

    // MARK: today's focus

    /// The best rung your wallet affords, as three steps in the bonus city.
    @ViewBuilder private var focusPlan: some View {
        let wallet = knownWallet(view)
        if let a = view.advice, let r = a.ladder.filter({ $0.toBuy(view) <= wallet && $0.gain > 0 }).max(by: { $0.gain < $1.gain }) {
            let p = Profile.current
            VStack(alignment: .leading, spacing: 8) {
                SectionTitle(text: view.premium == false ? "Next refining run in \(a.bonus_city)" : "Next focus run in \(a.bonus_city)")
                    .help("The most profitable rung your wallet covers. Premium gives 10,000 focus a day, capped at 30,000.")
                if let line = focusLine(view) { Text(line).font(.subheadline).foregroundStyle(Theme.A.muted) }
                NumberedStep(n: 1, title: "Buy \(formatted(max(0, r.raw_needed - owned(r)))) T\(r.tier) \(p.noun)" + (r.lower_needed > 0 ? " and \(formatted(r.lower_needed)) T\(r.tier - 1) refined" : ""),
                             detail: owned(r) > 0 ? "you have \(formatted(min(owned(r), r.raw_needed))) of the \(formatted(r.raw_needed)) \(p.noun) (bank, bag); buy the rest in \(a.bonus_city)" : "in \(a.bonus_city), or bring your own", value: signed(-r.toBuy(view)), valueColor: Theme.A.muted)
                NumberedStep(n: 2, title: view.premium == false ? "Refine \(formatted(r.crafts))" : "Refine \(formatted(r.crafts)) with focus", detail: view.premium == false ? "36.7% return in \(a.bonus_city), no focus without premium" : "53.9% return in \(a.bonus_city)")
                NumberedStep(n: 3, title: "Sell the \(r.refined) there", detail: "fees included", value: signed(r.gain))
            }
        }
    }

    // MARK: methods and tactics

    private func rank(_ m: Guide.Method) -> Int {
        var r = ["high": 30, "medium": 20, "low": 10][m.fit] ?? 0
        if m.premium == true, view.premium_info?.active == true { r += 3 }
        if m.category == "gathering" || m.category == "refining", !view.gathered.isEmpty { r += 2 }
        return r
    }

    private func methods(_ g: Guide) -> some View {
        let fits = g.methods.filter { $0.solo && ["blue", "yellow", "city", "island", "any"].contains($0.zone) }.sorted { rank($0) > rank($1) }
        return VStack(alignment: .leading, spacing: 8) {
            SectionTitle(text: "Ways to make silver").help("Solo, blue and yellow zones only. Silver per hour ranges are what the sources claim (\(g.updated)), not measured.")
            ForEach(fits) { m in
                VStack(alignment: .leading, spacing: 6) {
                    Button {
                        if open.contains(m.id) { open.remove(m.id) } else { open.insert(m.id) }
                    } label: {
                        HStack(spacing: 10) {
                            Circle().fill(m.fit == "high" ? Theme.A.good : m.fit == "medium" ? Theme.A.gold : Theme.A.muted).frame(width: 8, height: 8)
                            Text(m.name).font(.headline)
                            Spacer()
                            if m.silver.lowercased() != "unknown" { Text(m.silver).font(.subheadline).foregroundStyle(Theme.silver) }
                            Image(systemName: open.contains(m.id) ? "chevron.up" : "chevron.down").foregroundStyle(Theme.A.muted)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    if open.contains(m.id) {
                        Text(m.why).font(.subheadline).foregroundStyle(Theme.A.muted)
                        ForEach(Array(m.steps.enumerated()), id: \.offset) { i, s in Text("\(i + 1). \(s)").font(.subheadline) }
                        Text("Risk: \(m.risk)").font(.caption).foregroundStyle(Theme.A.muted)
                        Text("Meta: \(m.meta)").font(.caption).foregroundStyle(Theme.A.muted)
                        HStack(spacing: 10) {
                            ForEach(m.sources, id: \.self) { s in
                                if let u = URL(string: s.url) { Link("\(s.title) (\(s.date))", destination: u).font(.caption) }
                            }
                        }
                    }
                }
                .card(padding: 12)
            }
        }
    }

    private func tactics(_ g: Guide) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            SectionTitle(text: "Tactics")
            ForEach(g.tactics, id: \.self) { t in
                HStack(alignment: .top, spacing: 8) {
                    Text("•").foregroundStyle(Theme.A.gold)
                    Text(t.text).font(.subheadline)
                    if let s = t.source, let u = URL(string: s) { Link("source", destination: u).font(.caption) }
                }
            }
        }
    }
}

/// The wallet as last seen. A new session knows it only after the first silver change, so the
/// last known value is kept across sessions; without it every ladder rung looked unaffordable.
@MainActor func knownWallet(_ v: GameView) -> Int {
    if let s = v.today?.silver { UserDefaults.standard.set(s, forKey: "lastWallet"); return s }
    return UserDefaults.standard.integer(forKey: "lastWallet")
}

/// Focus now: what the game last said (it sends focus only when it changes), plus premium's
/// 10,000 a day since, capped at 30,000.
func focusNow(_ v: GameView) -> (left: Int, seen: Date, grown: Bool)? {
    guard let f = v.focus, f.count == 2 else { return nil }
    let seen = Date(timeIntervalSince1970: f[1])
    guard v.premium_info?.active == true else { return (Int(f[0]), seen, false) }
    let grown = min(30_000, f[0] + Date().timeIntervalSince(seen) / 86400 * 10_000)
    return (Int(grown), seen, Int(grown) > Int(f[0]))
}

func focusLine(_ v: GameView) -> String? {
    guard let f = focusNow(v) else { return "Focus left: not seen yet. The game sends it when you spend focus." }
    let when = f.seen.formatted(date: Calendar.current.isDateInToday(f.seen) ? .omitted : .abbreviated, time: .shortened)
    return f.grown ? "Focus: ~\(formatted(f.left)) (\(when) last seen, plus premium's daily focus since)" : "Focus: \(formatted(f.left)) (\(when))"
}

/// The next gathering and refining tier of your resource still to open: fame done, fame needed,
/// and the hours that takes at this week's pace (the game sends it on every map change).
struct UnlocksCard: View {
    let view: GameView
    var body: some View {
        let us = view.unlocks ?? []
        if !us.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionTitle(text: "Next unlocks")
                    .help("From your Destiny Board, sent by the game on every map change. Hours: this week's fame per hour of play (kill fame left out for gathering).")
                ForEach(us, id: \.self) { u in
                    let share = u.needed > 0 ? u.fame / u.needed : 0
                    VStack(alignment: .leading, spacing: 4) {
                        HStack {
                            Text("T\(u.tier) \(Profile.current.noun) \(u.kind == "gather" ? "gathering" : "refining")").font(.headline)
                            Spacer()
                            Text("\(formatted(Int(u.fame))) / \(formatted(Int(u.needed))) fame").monospacedDigit()
                        }
                        ProgressView(value: min(share, 1)).tint(Theme.A.gold)
                        if let h = hours(u) { Text(h).font(.caption).foregroundStyle(Theme.A.muted) }
                    }
                }
            }
            .card()
        }
    }

    /// "~14 h of gathering at this week's pace".
    private func hours(_ u: GameView.Unlock) -> String? {
        guard u.kind == "gather", let w = view.periods?.week, w.seconds > 600 else { return nil }
        let perHour = Double(max(w.fame - w.kill_fame, 0)) / (Double(w.seconds) / 3600)
        guard perHour > 0 else { return nil }
        let h = (u.needed - u.fame) / perHour
        return "~\(Int(h.rounded(.up))) h of play at this week's pace (\(compact(Int(perHour))) fame/h)"
    }
}
