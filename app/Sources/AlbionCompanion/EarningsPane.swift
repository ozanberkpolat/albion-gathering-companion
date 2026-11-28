import SwiftUI

/// Log (was Earnings): what happened. This session / today / this week, the bank, premium worth.
struct EarningsPane: View {
    let view: GameView
    let restart: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            PeriodStats(view: view, restart: restart)
            if let bank = view.bank, !bank.isEmpty { BankCard(items: bank, value: view.bank_value, kg: view.bank_kg) }
            PremiumCard(view: view)
        }
    }
}

/// This session / today / this week. Gathering and the wallet are exact; fame is pro-rated per
/// session.
struct PeriodStats: View {
    let view: GameView
    let restart: () -> Void
    @AppStorage("period") private var period = 0

    var body: some View {
        let ps = view.periods
        let p = [ps?.session, ps?.today, ps?.week][period]
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Picker("Period", selection: $period) {
                    Text("This session").tag(0); Text("Today").tag(1); Text("This week").tag(2)
                }
                .pickerStyle(.segmented).labelsHidden().frame(width: 340)
                Spacer()
                if period == 0 { Button("End session", action: restart).controlSize(.small) }
            }
            if let p {
                HStack(spacing: 12) {
                    StatTile(label: "Time", value: String(format: "%d h %02d m", p.seconds / 3600, p.seconds / 60 % 60))
                    StatTile(label: "Gathered", value: formatted(p.units), note: p.value.map { "~\(compact($0)) worth" })
                    StatTile(label: "Silver / h", value: p.per_hour.map(compact) ?? "n/a", color: Theme.silver)
                    StatTile(label: "Wallet", value: signed(p.wallet), color: p.wallet >= 0 ? Theme.A.good : Theme.A.bad)
                    StatTile(label: "Fame", value: compact(p.fame), color: Theme.fame, note: p.fame_per_hour.map { "\(compact($0))/h" })
                }
            }
        }
    }
}

/// What is in the bank by the bag ledger (bag on entering a bank minus bag on leaving).
struct BankCard: View {
    let items: [GameView.Item]
    let value: Int?
    var kg: Double? = nil
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                SectionTitle(text: "In the bank").help("Taken from your bag at bank visits since 27 Nov. Phone play and older deposits are not counted.")
                Spacer()
                if let value { Text("~\(compact(value))").font(.headline).foregroundStyle(Theme.silver) }
            }
            HStack(spacing: 14) {
                ForEach(items.filter { !$0.name.isEmpty && !$0.name.hasPrefix("item #") }.sorted { $0.count > $1.count }.prefix(8), id: \.self) { i in
                    HStack(spacing: 5) { TierBadge(tier: i.tier); Text("\(formatted(i.count)) \(i.name)") }
                }
            }
            if let h = haulLine(kg) { Text(h).font(.caption).foregroundStyle(Theme.A.muted) }
        }
        .card()
    }
}

/// One line per stack in the bag: the best way to turn it into silver, and how much better that
/// is than selling it raw.
struct BagSection: View {
    let view: GameView

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                SectionTitle(text: view.bag_source == "inventory" ? "Your bag" : "Gathered this session")
                    .help(footer)
                Spacer()
                if let bag = view.bag { Text("~\(compact(bag.total))").font(.headline).foregroundStyle(Theme.silver) }
            }
            if let e = view.price_error { Text("Prices failed: \(e)").font(.caption).foregroundStyle(Theme.A.bad) }
            if view.plans.isEmpty {
                Text(view.prices_age_min == nil ? "Waiting for prices…" : "Nothing to refine or sell in the bag.").foregroundStyle(Theme.A.muted)
            } else {
                Card {
                    ForEach(view.plans, id: \.self) { plan in PlanRow(plan: plan) }
                }
            }
        }
    }

    private var footer: String {
        var parts = [view.premium == true ? "tax 4% + 2.5% listing" : "tax 8% + 2.5% listing",
                     view.station_price > 0 ? "station \(view.station_price) per 100 nutrition" : "station fee not set"]
        if let a = view.prices_age_min { parts.append("prices \(a) min old (Albion Data Project)") }
        return parts.joined(separator: " · ")
    }
}

/// A stack in one line: what to do with it and what it brings, then the alternatives in small
/// print (selling here, refining) with how much more the best one gives (owner, 2026-11-28).
struct PlanRow: View {
    let plan: GameView.Plan

    var body: some View {
        let best = plan.paths.first(where: \.best)
        let here = plan.paths.first { $0.kind == "raw-here" }
        let others = plan.paths.filter { $0 != best }.sorted { $0.net > $1.net }.prefix(2)
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 8) {
                TierBadge(tier: plan.tier, enchant: enchantOf(plan.id))
                Text("\(formatted(plan.count)) \(plan.item)").font(.headline).lineLimit(1)
                Spacer()
                if let b = best {
                    Text(pathTitle(b)).font(.subheadline).lineLimit(1).help(pathDetail(b))
                    Text(signed(b.net)).font(.headline).monospacedDigit().foregroundStyle(Theme.A.good).frame(minWidth: 70, alignment: .trailing)
                }
            }
            HStack(spacing: 0) {
                Text(others.map { "\(shortTitle($0)) \(signed($0.net))" }.joined(separator: " · ")).help(others.map { pathTitle($0) + ": " + pathDetail($0) }.joined(separator: "\n"))
                Spacer()
                if let b = best, let h = here, b != h, b.net > h.net {
                    Text("+\(compact(b.net - h.net)) vs selling here").foregroundStyle(Theme.A.good)
                }
            }
            .font(.caption).foregroundStyle(Theme.A.muted)
            if !plan.missing.isEmpty {
                Text("No price for " + plan.missing.joined(separator: ", ")).font(.caption).foregroundStyle(Theme.A.bad)
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
    }

    private func shortTitle(_ p: GameView.Path) -> String {
        switch p.kind {
        case "raw-here": return "sell here"
        case "raw": return "raw in \(p.sell_city)"
        case let k where k.hasSuffix("focus"): return "focus refine"
        default: return "refine"
        }
    }
}

/// Plan page: the bank's raw stacks, each with what to do with it.
struct BankPlans: View {
    let view: GameView
    var body: some View {
        if let plans = view.bank_plans, !plans.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    SectionTitle(text: "In the bank").help("Raw stacks in your bank (bag ledger), priced from \(Profile.current.home). City-to-city legs cost a teleport unless Settings › Profile says you walk.")
                    Spacer()
                    let gain = plans.compactMap { p in p.paths.first(where: \.best).map { b in b.net - (p.paths.first { $0.kind == "raw-here" }?.net ?? b.net) } }.reduce(0, +)
                    if gain > 0 { Text("+\(compact(gain)) over selling all here").font(.subheadline).foregroundStyle(Theme.A.good) }
                }
                Card { ForEach(plans, id: \.self) { PlanRow(plan: $0) } }
            }
        }
    }
}

func pathTitle(_ p: GameView.Path) -> String {
    switch p.kind {
    case "refine": return "Refine in \(p.refine_city ?? "?"), sell in \(p.sell_city)"
    case "refine-focus": return "Refine with focus in \(p.refine_city ?? "?"), sell in \(p.sell_city)"
    case "refine-here": return "Refine and sell in \(p.sell_city)"
    case "refine-here-focus": return "Refine with focus and sell in \(p.sell_city)"
    case "raw-here": return "Sell raw in \(p.sell_city)"
    default: return "Sell raw in \(p.sell_city)"
    }
}

func pathDetail(_ p: GameView.Path) -> String {
    var d = "\(p.units) × \(formatted(p.unit_price))"
    if p.kind.hasPrefix("refine") {
        d = "~\(p.units) × \(formatted(p.unit_price)), return \(String(format: "%.1f", (p.return_rate ?? 0) * 100))%"
        if p.bought > 0 { d += ", − \(p.bought) lower tier × \(formatted(p.bought_price))" }
        if p.fee > 0 { d += ", − station \(formatted(p.fee))" }
        if p.focus > 0 { d += ", \(formatted(p.focus)) focus" }
    }
    if let t = p.travel, t > 0 { d += ", − teleport \(formatted(t))" }
    if p.how == "instant" { d += ", instant (buy order)" }
    if p.spike == true { d += ", listing far above the week's average: priced at the average" }
    if let v = p.volume { d += ", ~\(compact(v)) a day trade there" }
    return d
}

/// City-to-city resource trading: the five best routes.
struct TradeList: View {
    let view: GameView
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionTitle(text: "Trade routes")
                .help("Per unit, after tax, listing fee and teleport fee. Safe: walking through blue zones only. Fast: fewer maps through yellow (red only if your risk setting allows it); trade goods are full loot in red. Instant: sell into the buy order. Order: list and wait. Prices up to 4 hours old.")
            if view.trades.isEmpty {
                Text("No route above 5% with fresh prices.").foregroundStyle(Theme.A.muted)
            } else {
                Card {
                    ForEach(view.trades.prefix(5), id: \.self) { t in
                        Row {
                            HStack(spacing: 6) {
                                TierBadge(tier: t.tier)
                                Text(t.enchant > 0 ? "\(t.name) .\(t.enchant)" : t.name).lineLimit(1)
                                Text("\(t.buy_city) → \(t.sell_city), \(t.how == "instant" ? "instant" : "order")").font(.caption).foregroundStyle(Theme.A.muted)
                                if let s = t.safe_hops { Text("safe \(s) maps").font(.caption).foregroundStyle(Theme.safety("blue").color) }
                                if let f = t.hops, f < (t.safe_hops ?? .max) { Text("fast \(f) maps").font(.caption).foregroundStyle(Theme.warning) }
                            }
                        } trailing: {
                            Text("+\(formatted(t.net))").font(.headline).foregroundStyle(Theme.silver)
                        }
                    }
                }
            }
        }
    }
}

/// "120 kg in the bank: 2 trips" from the carry weight in Settings.
func haulLine(_ kg: Double?) -> String? {
    guard let kg, kg >= 1 else { return nil }
    let carry = UserDefaults.standard.integer(forKey: "carryKg")
    guard carry > 0 else { return "~\(Int(kg)) kg in the bank. Set your carry weight in Settings › Profile to see the trips." }
    let trips = Int((kg / Double(carry)).rounded(.up))
    return "~\(Int(kg)) kg in the bank: \(trips) \(trips == 1 ? "trip" : "trips") at \(carry) kg."
}

/// Is premium worth it: its silver cost at today's gold price against what it brought you in the
/// last 30 days (+50% gathering, loot and fame, half the tax) plus a month of focus.
struct PremiumCard: View {
    let view: GameView
    var body: some View {
        if let p = view.premium_info, let cost = p.cost_silver, let value = p.month_value, p.sessions > 0 {
            let worth = value >= cost
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    SectionTitle(text: "Is premium worth it?")
                        .help("Premium: +50% gathering, mob silver and fame, 4% tax instead of 8%, 10,000 focus a day. Gold cost per 30 days is in Settings › Advanced.")
                    Spacer()
                    Text(worth ? "Yes" : "Not at your pace").font(.headline).foregroundStyle(worth ? Theme.A.good : Theme.A.bad)
                }
                Text("Costs ~\(compact(cost)) silver (\(formatted(p.gold_cost)) gold at \(formatted(p.gold_price ?? 0)) each). Brings ~\(compact(value)) a month at your pace.")
                Text(["gathering +\(compact(p.gather_bonus))", "mob silver +\(compact(p.loot_bonus))", "tax +\(compact(p.tax_bonus))",
                      p.focus_daily.map { "focus +\(compact($0 * 30))" }].compactMap { $0 }.joined(separator: " · "))
                    .font(.caption).foregroundStyle(Theme.A.muted)
                if let h = p.break_even_hours {
                    Text(h == 0 ? "The focus alone pays for it." : "Pays for itself after ~\(h) h of play a month.").font(.caption).foregroundStyle(Theme.A.muted)
                }
                Text("\(p.measured ? "Measured" : "Estimated") from \(p.sessions) sessions, \(String(format: "%.1f", p.hours)) h in the last 30 days.")
                    .font(.caption2).foregroundStyle(Theme.A.muted)
            }
            .card()
        }
    }
}

/// Labourer journals: an empty one in the bag fills with the fame of your gathering; a full one
/// sells. The best tier by profit per fame, and what the period's fame would have made.
struct JournalCard: View {
    let view: GameView
    var body: some View {
        let js = view.journals ?? []
        if let best = js.max(by: { $0.per_kfame < $1.per_kfame }), best.profit > 0 {
            let ps = view.periods
            // this week's fame: its own fixed period, not the Log page's picker
            let p = ps?.week
            let fame = max((p?.fame ?? 0) - (p?.kill_fame ?? 0), 0)
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    SectionTitle(text: "Labourer journals")
                        .help("Carry an empty journal of your resource while gathering: it fills with the fame. Profit = a full one sold after tax and listing fee, minus the empty one. Prices up to a day old.")
                    Spacer()
                    if fame > 0 { Text("+~\(compact(fame * best.per_kfame / 1000))").font(.headline).foregroundStyle(Theme.silver) }
                }
                Text("Best: T\(best.tier). Buy empty in \(best.empty_city) for \(formatted(best.empty)), sell full in \(best.full_city) for \(formatted(best.full)): +\(formatted(best.profit)) each, \(formatted(best.fame)) fame to fill.")
                if fame > 0 {
                    Text("This week's \(formatted(fame)) fame (kills not counted) would have filled \(String(format: "%.1f", Double(fame) / Double(best.fame))) of them.")
                        .font(.caption).foregroundStyle(Theme.A.muted)
                }
                HStack(spacing: 12) {
                    ForEach(js, id: \.self) { j in
                        HStack(spacing: 4) {
                            TierBadge(tier: j.tier)
                            Text("\(signed(j.profit))").font(.caption).monospacedDigit().foregroundStyle(j.profit > 0 ? Theme.A.ink : Theme.A.bad)
                        }
                    }
                }
            }
            .card()
        }
    }
}
