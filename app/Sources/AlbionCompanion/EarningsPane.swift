import SwiftUI

/// Earnings: this session / today / this week, the bank, what to do with the bag, focus, trade.
struct EarningsPane: View {
    let view: GameView
    let restart: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            PeriodStats(view: view, restart: restart)
            if let bank = view.bank, !bank.isEmpty { BankCard(items: bank, value: view.bank_value) }
            BagSection(view: view)
            FocusUses(view: view)
            TradeList(view: view)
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
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                SectionTitle(text: "In the bank").help("Taken from your bag at bank visits since 27 Nov. Phone play and older deposits are not counted.")
                Spacer()
                if let value { Text("~\(compact(value))").font(.headline).foregroundStyle(Theme.silver) }
            }
            HStack(spacing: 14) {
                ForEach(items.sorted { $0.count > $1.count }.prefix(8), id: \.self) { i in
                    HStack(spacing: 5) { TierBadge(tier: i.tier); Text("\(formatted(i.count)) \(i.name)") }
                }
            }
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

/// A stack: its best path, the best focus path when that is better, and the raw sale.
struct PlanRow: View {
    let plan: GameView.Plan

    var body: some View {
        let best = plan.paths.first(where: \.best)
        let focus = plan.paths.filter { $0.kind.hasSuffix("focus") }.max { $0.net < $1.net }
        let raw = plan.paths.filter { $0.kind.hasPrefix("raw") }.max { $0.net < $1.net }
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                TierBadge(tier: plan.tier)
                Text("\(formatted(plan.count)) \(plan.item)").font(.headline)
                Spacer()
                if let b = best { Text(formatted(b.net)).font(.headline).foregroundStyle(Theme.A.good) }
            }
            if let b = best { line(b, highlight: true) }
            if let f = focus, f.net > (best?.net ?? 0) { line(f, highlight: false) }
            if let r = raw, r != best { line(r, highlight: false) }
            if !plan.missing.isEmpty {
                Text("No price for " + plan.missing.joined(separator: ", ")).font(.caption).foregroundStyle(Theme.A.bad)
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
    }

    private func line(_ p: GameView.Path, highlight: Bool) -> some View {
        HStack {
            Text(pathTitle(p)).font(.subheadline).foregroundStyle(highlight ? Theme.A.ink : Theme.A.muted)
            Spacer()
            Text(formatted(p.net)).font(.subheadline).monospacedDigit().foregroundStyle(highlight ? Theme.A.good : Theme.A.muted)
        }
        .help(pathDetail(p))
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

/// The best ways to spend focus on bought raw.
struct FocusUses: View {
    let view: GameView
    var body: some View {
        if let p = view.premium_info, !p.focus.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                SectionTitle(text: "Focus on bought fiber (\(formatted(p.focus_budget)) a day)")
                    .help("Up to T\(p.focus_max_tier) (\(p.focus_tier_auto ? "highest tier you gathered" : "from Settings")). Buy raw where cheapest, refine in the bonus city, sell where it pays most.")
                Card {
                    ForEach(p.focus.prefix(4), id: \.self) { f in
                        Row {
                            HStack(spacing: 8) {
                                TierBadge(tier: f.tier)
                                Text(f.enchant > 0 ? "\(f.name) .\(f.enchant)" : f.name)
                                Text("\(f.buy_city) → \(f.refine_city) → \(f.sell_city)").font(.caption).foregroundStyle(Theme.A.muted)
                            }
                        } trailing: {
                            Text("\(String(format: "%.1f", f.silver_per_focus))/focus").font(.caption).foregroundStyle(Theme.A.muted)
                            Text(signed(f.profit)).font(.headline).foregroundStyle(Theme.silver).frame(width: 70, alignment: .trailing)
                        }
                    }
                }
            }
        }
    }
}

/// City-to-city resource trading: the five best routes.
struct TradeList: View {
    let view: GameView
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionTitle(text: "Trade routes")
                .help("Per unit, after tax, listing fee and teleport fee. Instant: sell into the buy order. Order: list and wait. Prices up to 4 hours old.")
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
