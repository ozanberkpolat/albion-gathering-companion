import SwiftUI

/// The one answer to "what do I do with my focus" (audit 2026-11-28): Today's "Next", the Plan
/// page and the daily notification all read `FocusPlan.make`. It sizes runs to the focus you
/// have now (not a full 30,000 pool), puts watering your island first when that pays more per
/// focus, and takes prices you type when you saw better ones in game.
struct FocusPlan {
    struct Run: Hashable {
        let rung: GameView.Rung
        let crafts: Int
        let rawBuy: Int, lowerBuy: Int
        let cost: Int, profit: Int
        var perFocus: Double { crafts > 0 ? Double(profit) / Double(crafts * rung.focus_per_craft) : 0 }
    }
    struct Watering { let plants: Int; let focus: Int; let silver: Int; let done: Bool
        var perFocus: Double { focus > 0 ? Double(silver) / Double(focus) : 0 } }

    let focus: Int?
    let watering: Watering?
    /// Focus left for refining after the island's share.
    let budget: Int
    /// Best first, by silver.
    let runs: [Run]

    var best: Run? { runs.first }

    /// Typed prices for one tier (raw, lower-tier refined, sale); nil = live price.
    struct Typed { var raw: Int?; var lower: Int?; var sell: Int? }

    @MainActor static func make(_ v: GameView, typed: [Int: Typed] = [:]) -> FocusPlan {
        let focus = focusNow(v)?.left
        let w = Island.watering(v)
        let left = focus ?? 30_000
        let reserve = (w?.done == false) ? (w?.focus ?? 0) : 0
        let budget = max(0, left - reserve)
        let wallet = knownWallet(v)
        let tax = v.premium == false ? 0.08 : 0.04
        let own = (v.bank ?? []) + (v.inventory ?? [])
        func have(_ id: String?) -> Int { own.filter { $0.id == id }.reduce(0) { $0 + $1.count } }
        let runs: [Run] = (v.advice?.ladder ?? []).compactMap { r in
            let t = typed[r.tier] ?? Typed()
            let rawP = Double(t.raw ?? r.raw_price), lowP = Double(t.lower ?? r.lower_price)
            let sellNet = t.sell.map { Double($0) * (1 - 0.025 - tax) } ?? r.sell_net
            let keep = 1 - r.return_rate
            let perCraft = (Double(r.raw_count) * rawP + Double(r.lower_count) * lowP) * keep + r.fee_per_craft
            guard r.focus_per_craft > 0, perCraft > 0 else { return nil }
            // what you own counts as already paid for when the wallet is the limit
            let ownedValue = Double(have(r.raw)) * rawP + Double(have(r.lower)) * lowP
            let byWallet = Int((Double(wallet) + ownedValue) / perCraft)
            let crafts = min(budget / r.focus_per_craft, byWallet)
            guard crafts > 0 else { return nil }
            let rawNeed = Int((Double(crafts * r.raw_count) * keep).rounded(.up))
            let lowNeed = Int((Double(crafts * r.lower_count) * keep).rounded(.up))
            let rawBuy = max(0, rawNeed - have(r.raw)), lowBuy = max(0, lowNeed - have(r.lower))
            let cost = Int(Double(rawBuy) * rawP + Double(lowBuy) * lowP)
            // owned material counted at its price: selling it raw is the alternative
            let profit = Int(Double(crafts) * (sellNet - r.fee_per_craft) - Double(rawNeed) * rawP - Double(lowNeed) * lowP)
            return Run(rung: r, crafts: crafts, rawBuy: rawBuy, lowerBuy: lowBuy, cost: cost, profit: profit)
        }
        .filter { $0.profit > 0 }
        .sorted { $0.profit > $1.profit }
        return FocusPlan(focus: focus, watering: w, budget: budget, runs: runs)
    }

    /// One line for Today and the notification.
    var line: String? {
        var parts: [String] = []
        if let w = watering, !w.done { parts.append("water your \(w.plants) plants (+\(compact(w.silver)))") }
        if let r = best { parts.append("refine T\(r.rung.tier): buy \(formatted(r.rawBuy)) raw" + (r.lowerBuy > 0 ? " + \(formatted(r.lowerBuy)) T\(r.rung.tier - 1) refined" : "") + ", \(formatted(r.crafts)) crafts, \(signed(r.profit))") }
        let s = parts.joined(separator: ", then ")
        return s.isEmpty ? nil : s.prefix(1).uppercased() + s.dropFirst()
    }
}

/// Your island as set on the Plan page: plants, crop, and the focus a watering takes (measured
/// from the game when you water).
enum Island {
    static var plants: Int { UserDefaults.standard.integer(forKey: "islandPlants") }
    static var seed: String { UserDefaults.standard.string(forKey: "islandSeed") ?? "" }
    /// Focus per watered plant: the last measured value, 250 until then (owner, 2026-11-28).
    static var focusPerPlant: Int {
        let n = UserDefaults.standard.integer(forKey: "waterFocus")
        return n > 0 ? n : 250
    }

    @MainActor static func watering(_ v: GameView) -> FocusPlan.Watering? {
        guard plants > 0, let c = v.farm?.first(where: { $0.seed == seed }) else { return nil }
        let wateredToday = v.focus_today?.first ?? 0
        if wateredToday > 0 {
            // measure: the focus spent on the island today, per plant
            let per = Int((wateredToday / Double(plants)).rounded())
            // a day with another crop watered too (turnips, 2026-11-29) reads far off: skip it;
            // spec lowers the cost slowly, so a real change stays inside the band
            let was = Double(focusPerPlant)
            if per > 20 && per < 2000 && abs(Double(per) - was) / was < 0.4 { UserDefaults.standard.set(per, forKey: "waterFocus") }
        }
        let focus = plants * focusPerPlant
        let silver = Int(Double(plants) * (c.per_plant_watered - c.per_plant))
        return FocusPlan.Watering(plants: plants, focus: focus, silver: silver, done: wateredToday >= Double(focus) * 0.5)
    }
}

/// Plan page: your focus now, watering first if it pays more, then the refining run sized to
/// what is left, with fields for the prices you see in game.
struct FocusBudgetCard: View {
    let view: GameView
    @State private var typed: [Int: FocusPlan.Typed] = [:]

    var body: some View {
        let plan = FocusPlan.make(view, typed: typed)
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .lastTextBaseline) {
                SectionTitle(text: "Focus budget")
                    .help("Sized to the focus you have now. Watering comes first when it brings more silver per focus than refining. Type the prices you see in game to replace the live ones.")
                Spacer()
                if let line = focusLine(view) { Text(line).font(.caption).foregroundStyle(Theme.A.muted) }
            }
            if let w = plan.watering {
                NumberedStep(n: 1, title: w.done ? "Island watered today" : "Water your \(w.plants) plants",
                             detail: "~\(formatted(w.focus)) focus, \(String(format: "%.1f", w.perFocus)) silver per focus", value: w.done ? "done" : "+\(compact(w.silver))",
                             valueColor: w.done ? Theme.A.muted : Theme.A.good)
            }
            if let r = plan.best {
                run(r, first: plan.watering == nil ? 1 : 2, budget: plan.budget)
                if plan.runs.count > 1 {
                    Text("Other tiers with this focus: " + plan.runs.dropFirst().prefix(4).map { "T\($0.rung.tier) \(signed($0.profit)) (\(String(format: "%.1f", $0.perFocus))/focus)" }.joined(separator: " · "))
                        .font(.caption).foregroundStyle(Theme.A.muted)
                }
            } else if plan.budget < 100 {
                Text("No focus left for refining today.").foregroundStyle(Theme.A.muted)
            } else {
                Text("No refining run makes a profit at these prices.").foregroundStyle(Theme.A.muted)
            }
        }
    }

    private func run(_ r: FocusPlan.Run, first n: Int, budget: Int) -> some View {
        let g = r.rung
        let city = view.advice?.bonus_city ?? "the bonus city"
        let age = max(0, Int(Date().timeIntervalSince1970) - g.seen) / 3600
        return VStack(alignment: .leading, spacing: 8) {
            NumberedStep(n: n, title: "Buy \(formatted(r.rawBuy)) T\(g.tier) raw" + (r.lowerBuy > 0 ? " and \(formatted(r.lowerBuy)) T\(g.tier - 1) refined" : ""),
                         detail: "in \(city); what you own is taken off", value: signed(-r.cost), valueColor: Theme.A.muted)
            NumberedStep(n: n + 1, title: "Refine \(formatted(r.crafts)) \(g.refined) with focus", detail: "\(formatted(r.crafts * g.focus_per_craft)) of your \(formatted(budget)) focus, \(Int(g.return_rate * 100))% return")
            NumberedStep(n: n + 2, title: "Sell them in \(city)", detail: "after tax and listing fee", value: signed(r.profit))
            HStack(spacing: 10) {
                priceField("raw", g.raw_price, \.raw, g.tier)
                if g.lower_count > 0 { priceField("T\(g.tier - 1) refined", g.lower_price, \.lower, g.tier) }
                priceField("sell", g.sell_price, \.sell, g.tier)
                if typed[g.tier] != nil { Button("Live prices") { typed[g.tier] = nil }.controlSize(.small) }
                Spacer()
                Text("prices \(age == 0 ? "under an hour" : "\(age) h") old").font(.caption).foregroundStyle(age > 6 ? Theme.A.bad : Theme.A.muted)
            }
        }
    }

    /// A price box showing the live price as placeholder; typing replaces it for this tier.
    private func priceField(_ label: String, _ live: Int, _ key: WritableKeyPath<FocusPlan.Typed, Int?>, _ tier: Int) -> some View {
        HStack(spacing: 4) {
            Text(label).font(.caption).foregroundStyle(Theme.A.muted)
            TextField(formatted(live), value: Binding(
                get: { typed[tier]?[keyPath: key] },
                set: { var t = typed[tier] ?? FocusPlan.Typed(); t[keyPath: key] = $0; typed[tier] = t }
            ), format: .number)
            .frame(width: 70).textFieldStyle(.roundedBorder).monospacedDigit()
        }
    }
}

/// Plan page: the island. Your plants and crop, what a day brings, focus split today, and what
/// the next island level pays back.
struct IslandCard: View {
    let view: GameView
    @AppStorage("islandPlants") private var plants = 0
    @AppStorage("islandSeed") private var seed = ""
    @AppStorage("islandNextCost") private var nextCost = 0
    @AppStorage("islandNextPlants") private var nextPlants = 18

    var body: some View {
        let crops = (view.farm ?? []).sorted { $0.per_plant_watered > $1.per_plant_watered }
        if !crops.isEmpty {
            let mine = crops.first { $0.seed == seed }
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    SectionTitle(text: "Island")
                        .help("Per plant: premium doubles the 3-6 crop yield; part of the seed comes back, more when watered. Seeds at the cheaper of market and island merchant. Live prices up to a day old.")
                    Spacer()
                    if let m = mine, plants > 0 {
                        Text("~\(compact(Int(Double(plants) * m.per_plant_watered))) a day").font(.headline).foregroundStyle(Theme.silver)
                    }
                }
                HStack(spacing: 12) {
                    Stepper("Plants: \(plants)", value: $plants, in: 0...200, step: 9)
                    Picker("Crop", selection: $seed) {
                        Text("Choose").tag("")
                        ForEach(crops, id: \.seed) { c in Text("T\(c.tier) \(cropName(c.product))").tag(c.seed) }
                    }
                    .frame(width: 200)
                }
                if let f = view.focus_today, f.count == 2, f[0] + f[1] > 0 {
                    Text("Focus today: \(formatted(Int(f[0]))) watering, \(formatted(Int(f[1]))) refining").font(.caption).foregroundStyle(Theme.A.muted)
                }
                Text("Best per watered plant: " + crops.prefix(4).map { "T\($0.tier) \(cropName($0.product)) \(compact(Int($0.per_plant_watered)))" }.joined(separator: " · "))
                    .font(.caption).foregroundStyle(Theme.A.muted)
                HStack(spacing: 8) {
                    Text("Next island level").font(.caption).foregroundStyle(Theme.A.muted)
                    TextField("cost", value: $nextCost, format: .number).frame(width: 90).textFieldStyle(.roundedBorder)
                    Text("adds").font(.caption).foregroundStyle(Theme.A.muted)
                    TextField("plants", value: $nextPlants, format: .number).frame(width: 50).textFieldStyle(.roundedBorder)
                    Text("plants").font(.caption).foregroundStyle(Theme.A.muted)
                    if let m = mine ?? crops.first, nextCost > 0, nextPlants > 0, m.per_plant_watered > 0 {
                        let days = Double(nextCost) / (Double(nextPlants) * m.per_plant_watered)
                        Text("pays back in ~\(Int(days.rounded(.up))) days").font(.caption.bold()).foregroundStyle(Theme.A.good)
                    }
                }
            }
            .card()
        }
    }

    private func cropName(_ id: String) -> String {
        (id.split(separator: "_").last.map(String.init) ?? id).capitalized
    }
}
