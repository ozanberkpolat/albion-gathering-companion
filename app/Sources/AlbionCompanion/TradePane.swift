import SwiftUI

/// Trade page (owner, 2026-11-30, the useful half of Albion Analyser, built in):
/// - Flipper: buy at the cheapest sell order in one market, sell in another, after tax.
/// - Farming advisor: per raw resource, sell raw or refine (with or without focus).
/// Prices: Albion Data Project (public uploads, with their age) with the live market window laid
/// over them. Nothing is bought or sold for you; it is a list to read.
struct TradePane: View {
    let view: GameView
    @AppStorage("profileServer") private var server = "europe"
    @AppStorage("profileResource") private var profileResource = "FIBER"
    @AppStorage("tradeKind") private var kind = ""
    @AppStorage("profileRisk") private var risk = "yellow"
    @AppStorage("marketWatch") private var watchRaw = MarketPane.defaultWatch
    @AppStorage("stationPrice") private var stationPrice = 0
    @AppStorage("tradeTab") private var tab = "flip"
    @AppStorage("tradeMaxAge") private var maxAge = 3
    @AppStorage("tradeInstant") private var instant = true
    @AppStorage("tradeSort") private var sort = "day"
    @AppStorage("tradeConvertCity") private var convertCity = ""
    /// Silver to spend on flips; 0 = the wallet the game last showed.
    @AppStorage("tradeBudget") private var budgetSet = 0
    @State private var red: Bool?
    @State private var book: [MarketPane.Key: MarketPane.Cell] = [:]
    @State private var bmBook: [MarketPane.Key: MarketPane.Cell] = [:]
    @State private var bmFetched: Date?
    @State private var bmProgress: String?
    @State private var volume: [MarketPane.Key: Int] = [:]
    @State private var fetched: Date?
    @State private var error: String?
    @State private var loading = false

    static let locations = MarketPane.allCities + [Trade.blackMarket]
    private var tax: Double { view.premium == false ? 0.08 : 0.04 }
    /// The farming advisor's resource: the profile's until picked here (never writes the profile).
    private var resource: String { kind.isEmpty ? profileResource : kind }
    /// Salvage & combine: one market, the home city until picked.
    private var where_: String { convertCity.isEmpty ? Profile.current.home : convertCity }
    private var budget: Int? { budgetSet > 0 ? budgetSet : view.today?.silver }
    private var includeRed: Bool { red ?? (risk == "red") }
    private var watch: [String] { watchRaw.split(separator: ",").map(String.init) }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                SectionTitle(text: "Trade")
                Picker("", selection: $tab) {
                    Text("Flipper").tag("flip")
                    Text("Black Market").tag("bm")
                    Text("Farming advisor").tag("farm")
                    Text("Salvage & combine").tag("convert")
                }
                .pickerStyle(.segmented).frame(width: 540)
                Spacer()
                if loading { ProgressView().controlSize(.small) }
                if let fetched { Text("Public data fetched \(fetched.formatted(.relative(presentation: .named)))").font(.caption).foregroundStyle(Theme.A.muted) }
                Button("Refresh") { Task { if bm { bmFetched = nil; await sweepBlackMarket() } else { await refresh() } } }.disabled(loading)
            }
            if let error { Text(error).font(.caption).foregroundStyle(Theme.A.bad) }
            if bm, let bmProgress { Text(bmProgress).font(.caption).foregroundStyle(Theme.A.muted) }
            switch tab {
            case "farm": farming
            case "convert": converting
            default: flipper
            }
        }
        .task(id: server + watchRaw + tab + where_) {
            while !Task.isCancelled {
                if bm {
                    await sweepBlackMarket()
                    try? await Task.sleep(for: .seconds(60))
                    continue
                }
                await refresh()
                // ponytail: salvage is ~12 requests, Black Market ~67; AODP answers 429 to a burst, so slower there
                try? await Task.sleep(for: .seconds(tab == "flip" ? 300 : 900))
            }
        }
    }

    private func cell(_ id: String, _ city: String) -> MarketPane.Cell { PublicPrices.merged(bm ? bmBook : book, view, id, city) }

    // MARK: flipper

    private var bm: Bool { tab == "bm" }

    private var flips: [Trade.Flip] {
        let ids = bm ? Trade.gearIds : Array(Set(Trade.goods.map(\.id) + watch))
        let locations = bm ? Trade.bmRoute : Self.locations
        let all = ids.flatMap { id in
            Trade.flips(id, kg: Trade.kg[id], cells: Dictionary(uniqueKeysWithValues: locations.map { ($0, cell(id, $0)) }),
                        tax: tax, instant: instant, maxAge: TimeInterval(maxAge * 3600), now: Date())
        }
        .filter { (bm ? $0.to == Trade.blackMarket : includeRed || !$0.red) && $0.buy <= (budget ?? .max) }
        switch sort {
        case "day":
            let v = { (f: Trade.Flip) in f.net * (carry(f) ?? 0) }
            return all.sorted { (v($0), $0.net) > (v($1), $1.net) }
        case "roi": return all.sorted { $0.roi > $1.roi }
        case "kg": return all.sorted { ($0.perKg ?? 0) > ($1.perKg ?? 0) }
        default: return all.sorted { $0.net > $1.net }
        }
    }

    /// Units the selling market sold on its last full day (fetched for the top items only).
    private func sold(_ f: Trade.Flip) -> Int? { volume[MarketPane.Key(item: f.item, city: f.to)] }
    /// ponytail: a fifth of a day's sales, a guess that leaves room for the other sellers; change here if fills say otherwise
    private func carry(_ f: Trade.Flip) -> Int? { sold(f).map { max(1, $0 / 5) } }
    /// The items whose daily sales are fetched: best profit per unit first, whatever the sort.
    private var volumeIds: [String] { Array(Set(flips.sorted { $0.net > $1.net }.prefix(60).map(\.item))).sorted() }

    private var flipper: some View {
        let list = Array(flips.prefix(60))
        return VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 16) {
                if !bm {
                    Picker("Sell by", selection: $instant) {
                        Text("Buy order (instant)").tag(true)
                        Text("Sell order (wait)").tag(false)
                    }
                    .frame(width: 260)
                }
                Picker("Prices newer than", selection: $maxAge) {
                    ForEach([1, 3, 6, 24], id: \.self) { Text("\($0) h").tag($0) }
                }
                .frame(width: 200)
                Picker("Sort", selection: $sort) {
                    Text("Profit per day (sells)").tag("day")
                    Text("Profit per unit").tag("profit")
                    Text("Return %").tag("roi")
                    Text("Silver per 100 kg").tag("kg")
                }
                .frame(width: 220)
                if !bm { Toggle("Caerleon and Black Market (red zones)", isOn: Binding(get: { includeRed }, set: { red = $0 })) }
            }
            .font(.caption)
            HStack(spacing: 8) {
                Text("Silver to spend").foregroundStyle(Theme.A.muted)
                TextField("wallet", value: $budgetSet, format: .number).frame(width: 110).multilineTextAlignment(.trailing)
                Text(budgetSet > 0 ? "" : budget.map { "= your wallet, \(formatted($0))" } ?? "(the wallet shows once you are in game; 0 = no limit)").foregroundStyle(Theme.A.muted)
                if budgetSet > 0 { Button("Use wallet") { budgetSet = 0 }.buttonStyle(.link) }
            }
            .font(.caption)
            if bm, let budget, let plan = Optional(Trade.basket(flips, budget: budget)), !plan.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    Text("With \(formatted(budget)) silver: one of each, best return first, \(plan.count) items for \(formatted(plan.reduce(0) { $0 + $1.buy })), about +\(formatted(plan.reduce(0) { $0 + $1.net })) at the Black Market")
                        .font(.body.weight(.semibold)).foregroundStyle(Theme.A.ink)
                    Text(plan.prefix(12).map { "\(ItemCatalog.shared.name($0.item)) \(Trade.ench($0.item)) +\(compact($0.net))" }.joined(separator: " · ") + (plan.count > 12 ? " · …" : ""))
                        .font(.caption).foregroundStyle(Theme.A.muted)
                }
                .card()
            }
            if list.isEmpty {
                Text(bm && bmBook.isEmpty ? "Fetching the Black Market from the public data, a part every few seconds; the list fills as it goes." : !bm && book.isEmpty ? "Waiting for prices." : "No flip above zero with prices this fresh. Allow older prices or the red-zone markets.")
                    .foregroundStyle(Theme.A.muted).card()
            } else {
                ScrollView(.horizontal) {
                    Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 8) {
                        GridRow {
                            ForEach(["Item", "Buy in", "Sell in", "Profit / unit", "Return", "Per 100 kg", "Sold / day", "Carry up to", "Profit / day"], id: \.self) {
                                Text($0).font(.caption.weight(.semibold)).foregroundStyle(Theme.A.muted)
                            }
                        }
                        Divider()
                        ForEach(list) { f in
                            GridRow {
                                HStack(spacing: 6) {
                                    TierBadge(tier: Int(f.item.dropFirst().prefix(1)), enchant: enchantOf(f.item))
                                    Text(ItemCatalog.shared.name(f.item)).foregroundStyle(Theme.A.ink)
                                        .textSelection(.enabled)
                                }
                                .frame(minWidth: 200, alignment: .leading)
                                side(f.from, f.buy, f.buyAt)
                                side(f.to, f.sell, f.sellAt, red: f.red, live: f.live)
                                Text("+" + formatted(f.net)).font(.body.weight(.semibold)).monospacedDigit().foregroundStyle(Theme.A.good)
                                Text("\(Int(f.roi * 100))%").monospacedDigit().foregroundStyle(Theme.A.ink)
                                Text(f.perKg.map { compact(Int($0 * 100)) } ?? "–").monospacedDigit().foregroundStyle(Theme.A.muted)
                                Text(sold(f).map { compact($0) } ?? "–").monospacedDigit().foregroundStyle((sold(f) ?? 0) < 5 ? Theme.A.bad : Theme.A.muted)
                                Text(carry(f).map { compact($0) } ?? "–").monospacedDigit().foregroundStyle(Theme.A.ink)
                                Text(carry(f).map { "+" + compact($0 * f.net) } ?? "–").monospacedDigit().foregroundStyle(Theme.A.good)
                            }
                            Divider()
                        }
                    }
                    .padding(14)
                }
                .background(Theme.A.card, in: RoundedRectangle(cornerRadius: 10))
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(Theme.A.edge))
            }
            Text(bm ? "Every weapon, armor piece, off-hand, bag and cape, T4 to T8 with enchantments, normal quality, that fits the silver above: Caerleon's cheapest sell order against the Black Market's best buy order after \(Int(tax * 100))% tax, from the Albion Data Project (prices other players' data clients uploaded, with their age; the game encrypts its market answers, so this app cannot read them itself). The plan buys one of each because a Black Market order may be for one item. Its orders fill fast: check the Black Market in game before you buy in Caerleon. Sold / day is the Black Market's last full day, red under 5. Over 300% return is left out." : "Items: every raw and refined resource plus your Market watchlist (add gear there to check it against the Black Market). Profit is per unit after \(Int(tax * 100))% tax\(instant ? "" : " and the 2.5% listing fee"). The public data has no order sizes: the cheapest order may be one unit. Check in game before you carry. Sold / day is the selling market's last full day, red under 5: what you carry there may stay in your bank. Carry up to is a fifth of that, room for the other sellers; Profit / day is that many sold. Sorting by profit per day puts what really sells first. Flips over 300% return are left out: nearly always a stale or one-unit order.")
                .font(.caption).foregroundStyle(Theme.A.muted)
        }
    }

    private func side(_ city: String, _ price: Int, _ at: Date, red: Bool = false, live: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(city).foregroundStyle(red ? Theme.A.bad : Theme.A.ink)
            Text("\(formatted(price)) · \(live ? "in game " : "")\(Trade.age(at))").font(.caption).monospacedDigit().foregroundStyle(Theme.A.muted)
        }
    }

    // MARK: salvage & combine

    private var converting: some View {
        let rows = Trade.conversions.compactMap { Trade.convert($0, cell: { cell($0, where_) }, tax: tax, maxAge: TimeInterval(maxAge * 3600), now: Date()) }
            .sorted { $0.best > $1.best }
        let list = Array(rows.prefix(60))
        return VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 16) {
                Picker("Market", selection: Binding(get: { where_ }, set: { convertCity = $0 })) {
                    ForEach(MarketPane.allCities, id: \.self) { Text($0).tag($0) }
                }
                .frame(width: 220)
                Picker("Prices newer than", selection: $maxAge) {
                    ForEach([1, 3, 6, 24], id: \.self) { Text("\($0) h").tag($0) }
                }
                .frame(width: 200)
            }
            .font(.caption)
            if list.isEmpty {
                Text(book.isEmpty ? "Waiting for prices." : "Nothing pays in \(where_) with prices this fresh.").foregroundStyle(Theme.A.muted).card()
            } else {
                ScrollView(.horizontal) {
                    Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 8) {
                        GridRow {
                            ForEach(["Buy", "Get", "By buy order", "Buy now"], id: \.self) {
                                Text($0).font(.caption.weight(.semibold)).foregroundStyle(Theme.A.muted)
                            }
                        }
                        Divider()
                        ForEach(list, id: \.c.input) { x in
                            GridRow {
                                VStack(alignment: .leading, spacing: 1) {
                                    itemName(x.c.input, count: Double(x.c.inCount))
                                    Text(x.c.kind == "salvage" ? "salvage at the repair station" : "combine at the map table").font(.caption).foregroundStyle(Theme.A.muted)
                                }
                                .frame(minWidth: 240, alignment: .leading)
                                VStack(alignment: .leading, spacing: 1) {
                                    itemName(x.c.output, count: x.c.outCount)
                                    Text("worth \(formatted(x.value)) \(x.sellNow ? "sold now" : "by sell order")").font(.caption).foregroundStyle(Theme.A.muted)
                                }
                                .frame(minWidth: 240, alignment: .leading)
                                profit(x.byOrder, cost: x.orderCost)
                                profit(x.now, cost: x.nowCost)
                            }
                            Divider()
                        }
                    }
                    .padding(14)
                }
                .background(Theme.A.card, in: RoundedRectangle(cornerRadius: 10))
                .overlay(RoundedRectangle(cornerRadius: 10).stroke(Theme.A.edge))
            }
            Text("All in one market. By buy order: one silver over the best buy order plus the 2.5% order fee; slower, and others outbid you. Buy now: the cheapest sell order. What you get is sold to the best buy order after \(Int(tax * 100))% tax, or by a sell order (2.5% more fee) when that pays more. Salvage gives 10 runes, souls, relics or shards per artifact, as players report: check one in game first. Hardcore expedition map level 2: a Master's Royal Sigil only by chance, 4 of 7 in one try, so 0.57 per map. Maps: 5 solo make a group map, 5 group make an Avalonian map, same tier and level.")
                .font(.caption).foregroundStyle(Theme.A.muted)
        }
    }

    private func itemName(_ id: String, count: Double) -> some View {
        HStack(spacing: 6) {
            Text(count == count.rounded() ? "\(Int(count))×" : String(format: "%.2f×", count)).monospacedDigit().foregroundStyle(Theme.A.muted)
            if !id.hasPrefix("QUESTITEM") { TierBadge(tier: Int(id.dropFirst().prefix(1)), enchant: enchantOf(id)) }
            Text(Trade.name(id)).foregroundStyle(Theme.A.ink)
        }
    }

    private func profit(_ p: Int?, cost: Int?) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(p.map { ($0 >= 0 ? "+" : "") + formatted($0) } ?? "–").font(.body.weight(.semibold)).monospacedDigit()
                .foregroundStyle(p.map { $0 > 0 ? Theme.A.good : Theme.A.bad } ?? Theme.A.muted)
            Text(cost.map { "cost \(formatted($0))" } ?? "no price").font(.caption).foregroundStyle(Theme.A.muted)
        }
    }

    // MARK: farming advisor

    private var farming: some View {
        let bonus = Trade.bonusCity[resource] ?? "Lymhurst"
        let rows = Trade.recipes.filter { $0.raw.contains("_\(resource)") && $0.tier >= 4 }.compactMap { r in
            Trade.advise(r, cells: { cell($0, $1) }, cities: MarketPane.allCities.filter { includeRed || $0 != "Caerleon" }, bonus: bonus, tax: tax, stationPrice: stationPrice, now: Date())
        }
        return VStack(alignment: .leading, spacing: 12) {
            Picker("Resource", selection: Binding(get: { resource }, set: { kind = $0 })) {
                ForEach(Profile.resources, id: \.0) { Text($0.1).tag($0.0) }
            }
            .pickerStyle(.segmented).frame(width: 420)
            ScrollView(.horizontal) {
                Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 8) {
                    GridRow {
                        ForEach(["Raw", "Sell raw (best buy order)", "Refine in \(bonus)", "With focus", "Do"], id: \.self) {
                            Text($0).font(.caption.weight(.semibold)).foregroundStyle(Theme.A.muted)
                        }
                    }
                    Divider()
                    ForEach(rows, id: \.raw) { a in
                        GridRow {
                            HStack(spacing: 6) {
                                TierBadge(tier: Int(a.raw.dropFirst().prefix(1)), enchant: enchantOf(a.raw))
                                Text(ItemCatalog.shared.name(a.raw)).foregroundStyle(Theme.A.ink)
                            }
                            .frame(minWidth: 180, alignment: .leading)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(a.rawPrice.map { formatted($0) } ?? "no data").font(.body.weight(.semibold)).monospacedDigit().foregroundStyle(Theme.A.ink)
                                Text(a.rawCity ?? "").font(.caption).foregroundStyle(Theme.A.muted)
                            }
                            gain(a.plain, note: a.soldIn.map { "sold in \($0)" })
                            gain(a.focus, note: a.perFocus.map { String(format: "%.1f silver per focus", $0) })
                            Text(a.verdict).font(.caption.weight(.semibold)).foregroundStyle(a.verdict.hasPrefix("Refine") ? Theme.A.good : Theme.A.ink)
                        }
                        Divider()
                    }
                }
                .padding(14)
            }
            .background(Theme.A.card, in: RoundedRectangle(cornerRadius: 10))
            .overlay(RoundedRectangle(cornerRadius: 10).stroke(Theme.A.edge))
            Text("Per raw unit, against selling it raw to the best buy order. Refining: return rate 36.7% in \(bonus) (53.9% with focus), the lower tier bought at its cheapest sell order there, the refined goods sold instantly to the best buy order after tax\(stationPrice > 0 ? ", station fee included" : ", station fee not counted (Settings)"). Refine when it adds \(Trade.refineWorth)+ per craft; focus pays from about \(Int(Trade.focusWorth)) silver per focus (island watering pays 15-20). Focus per craft is before your spec reductions, so your real silver per focus is higher. Prices up to a day old.")
                .font(.caption).foregroundStyle(Theme.A.muted)
        }
    }

    private func gain(_ g: Int?, note: String?) -> some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(g.map { ($0 >= 0 ? "+" : "") + formatted($0) } ?? "no data").font(.body.weight(.semibold)).monospacedDigit()
                .foregroundStyle(g.map { $0 > 0 ? Theme.A.good : Theme.A.bad } ?? Theme.A.muted)
            if let note { Text(note).font(.caption).foregroundStyle(Theme.A.muted) }
        }
    }

    // MARK: data

    /// The Black Market list: ~6,700 gear ids in 67 requests. AODP answers 429 to a burst, so one
    /// request every 6 s, each part shown as it lands, a 429 waits 90 s and tries the same part
    /// again. A full pass is kept for 30 min (also across tab switches).
    private func sweepBlackMarket() async {
        if let at = bmFetched, Date().timeIntervalSince(at) < 1800 { return }
        let ids = Trade.gearIds
        loading = true
        defer { loading = false }
        var i = 0, misses = 0
        while i < ids.count, !Task.isCancelled {
            do {
                let (part, _) = try await PublicPrices.fetch(Array(ids[i..<min(i + 100, ids.count)]), cities: Trade.bmRoute, server: server, history: false)
                bmBook.merge(part) { _, new in new }
                i += 100
                misses = 0
                error = nil
                bmProgress = "Black Market: \(min(i, ids.count) * 100 / ids.count)% of the gear fetched"
                try? await Task.sleep(for: .seconds(6))
            } catch {
                misses += 1
                guard misses < 4 else { self.error = "Public prices could not be fetched: \(error.localizedDescription)"; return }
                bmProgress = "Black Market: the Albion Data Project asks to slow down, trying again in 90 s (\(i * 100 / ids.count)% fetched)"
                try? await Task.sleep(for: .seconds(90))
            }
        }
        guard !Task.isCancelled else { return }
        bmFetched = Date()
        bmProgress = nil
        let top = volumeIds
        if !top.isEmpty, let r = try? await PublicPrices.fetch(top, cities: Trade.bmRoute, server: server) { volume = r.1 }
    }

    private func refresh() async {
        loading = true
        defer { loading = false }
        let convert = tab == "convert"
        let ids = convert ? Trade.convertIds : Array(Set(Trade.goods.map(\.id) + watch)).sorted()
        let locations = convert ? [where_] : Self.locations
        let step = 60
        var b: [MarketPane.Key: MarketPane.Cell] = [:]
        do {
            // ponytail: 60 ids per request keeps the URL short
            for i in stride(from: 0, to: ids.count, by: step) {
                let (part, _) = try await PublicPrices.fetch(Array(ids[i..<min(i + step, ids.count)]), cities: locations, server: server, history: false)
                b.merge(part) { a, _ in a }
                try? await Task.sleep(for: .seconds(2))
            }
            book = b
            fetched = Date()
            error = nil
        } catch {
            book.merge(b) { _, new in new }
            self.error = "Public prices could not be fetched: \(error.localizedDescription)"
            return
        }
        guard !convert else { return }
        // units sold per day, only for the items on top of the list
        let top = volumeIds
        if !top.isEmpty, let r = try? await PublicPrices.fetch(top, cities: locations, server: server) { volume = r.1 }
    }
}

/// The math, apart from the view.
enum Trade {
    static let blackMarket = "Black Market"
    static let bonusCity = ["FIBER": "Lymhurst", "HIDE": "Martlock", "WOOD": "Fort Sterling", "ORE": "Thetford", "ROCK": "Bridgewatch"]
    static let returnPlain = 0.367, returnFocus = 0.539, listingFee = 0.025
    static let bmRoute = ["Caerleon", blackMarket]
    /// What the Black Market buys: T4-T8 gear, every enchantment (~6,700 ids). Crests (_BP), banners, tools and skins left out.
    static let gearIds: [String] = ItemCatalog.shared.items.map(\.id).filter {
        $0.range(of: #"^T[4-8]_(MAIN|2H|OFF|HEAD|ARMOR|SHOES|BAG|CAPE)"#, options: .regularExpression) != nil
            && $0.range(of: #"TOOL|_UNIQUE|VANITY|SKIN|AVATAR|FISHINGROD|DEMOLITION|NONTRADABLE|TELLAFRIEND|QUESTITEM|LOOTBAG|ROYAL|_BP(@|$)|ARENA_BANNER"#, options: .regularExpression) == nil
    }
    /// "T6.2" style label for one id.
    static func ench(_ id: String) -> String { "T\(id.dropFirst().prefix(1)).\(id.split(separator: "@").dropFirst().first ?? "0")" }

    /// What to buy with `budget`: one of each flip, best return first, while the silver lasts.
    static func basket(_ flips: [Flip], budget: Int) -> [Flip] {
        var left = budget, out: [Flip] = []
        for f in flips.sorted(by: { $0.roi > $1.roi }) where f.buy <= left {
            out.append(f)
            left -= f.buy
        }
        return out
    }

    struct Good { let id: String; let kg: Double }
    struct Recipe { let refined: String; let value: Int; let raw: String; let rawCount: Int; let lower: String?; let lowerCount: Int; let focus: Int
        var tier: Int { Int(raw.dropFirst().prefix(1)) ?? 0 } }

    static func tsv(_ name: String) -> [[String]] {
        let url = Bundle.main.resourceURL?.appendingPathComponent("data/\(name)")
        let text = url.flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""
        return text.split(separator: "\n").filter { !$0.hasPrefix("#") }.map { $0.split(separator: "\t", omittingEmptySubsequences: false).map(String.init) }
    }

    static let goods: [Good] = tsv("trade.tsv").compactMap { f in f.count >= 2 ? Double(f[1]).map { Good(id: f[0], kg: $0) } : nil }
    static let kg: [String: Double] = Dictionary(goods.map { ($0.id, $0.kg) }, uniquingKeysWith: { a, _ in a })
    static let recipes: [Recipe] = tsv("recipes.tsv").compactMap { f in
        guard f.count >= 7, let v = Int(f[1]), let n = Int(f[3]), let fo = Int(f[6]) else { return nil }
        return Recipe(refined: f[0], value: v, raw: f[2], rawCount: n, lower: f[4].isEmpty ? nil : f[4], lowerCount: Int(f[5]) ?? 0, focus: fo)
    }

    /// Display name; the decayed dungeon maps and the hardcore expedition maps have none in items.txt.
    static func name(_ id: String) -> String {
        if let r = id.range(of: "QUESTITEM_EXP_TOKEN_D") {
            let rest = id[r.upperBound...]
            let level = rest.prefix { $0.isNumber }
            let place = rest.components(separatedBy: "_EXP_HRD_").last?.split(separator: "_").last.map { $0.capitalized } ?? ""
            return "Hardcore expedition map (Lvl. \(level)) \(place)"
        }
        let base = id.split(separator: "@").first.map(String.init) ?? id
        return ItemCatalog.shared.name(base.replacingOccurrences(of: #"_D\d$"#, with: "_1", options: .regularExpression))
    }

    static func age(_ d: Date) -> String {
        let m = max(0, Int(-d.timeIntervalSinceNow / 60))
        return m < 60 ? "\(m)m" : m < 2880 ? "\(m / 60)h" : "\(m / 1440)d"
    }

    // MARK: flips

    struct Flip: Identifiable {
        let item: String, from: String, buy: Int, buyAt: Date, to: String, sell: Int, sellAt: Date, net: Int, roi: Double, perKg: Double?, red: Bool
        /// The selling price came from the game's market window, not the public data.
        var live = false
        var id: String { item + from + to }
    }

    /// Buy at `from`'s cheapest sell order, sell at `to`: to its best buy order (instant), or by a
    /// sell order one silver under its cheapest (wait, listing fee). The Black Market only buys,
    /// and only instantly. Both prices must be newer than maxAge.
    static func flips(_ item: String, kg: Double?, cells: [String: MarketPane.Cell], tax: Double, instant: Bool, maxAge: TimeInterval, now: Date) -> [Flip] {
        func fresh(_ d: Date?) -> Date? { d.flatMap { now.timeIntervalSince($0) <= maxAge ? $0 : nil } }
        var out: [Flip] = []
        for (from, c) in cells where from != blackMarket {
            guard let buy = c.sell, let buyAt = fresh(c.sellAt) else { continue }
            for (to, d) in cells where to != from {
                let byOrder = instant || to == blackMarket
                let price = byOrder ? d.buy : d.sell.map { $0 - 1 }
                guard let sell = price, let sellAt = fresh(byOrder ? d.buyAt : d.sellAt) else { continue }
                let net = Int(Double(sell) * (1 - tax - (byOrder ? 0 : listingFee))) - buy
                // ponytail: over 300% is nearly always a stale or one-unit bait order
                guard net > 0, net <= 3 * buy else { continue }
                let red = [from, to].contains { $0 == "Caerleon" || $0 == blackMarket }
                out.append(Flip(item: item, from: from, buy: buy, buyAt: buyAt, to: to, sell: sell, sellAt: sellAt, net: net,
                                roi: Double(net) / Double(buy), perKg: kg.map { Double(net) / $0 }, red: red, live: d.live))
            }
        }
        return out
    }

    // MARK: salvage & combine

    struct Conversion { let kind: String; let input: String; let inCount: Int; let output: String; let outCount: Double }
    static let conversions: [Conversion] = tsv("convert.tsv").compactMap { f in
        guard f.count >= 5, let a = Int(f[2]), let b = Double(f[4]) else { return nil }
        return Conversion(kind: f[0], input: f[1], inCount: a, output: f[3], outCount: b)
    }
    static let convertIds: [String] = Array(Set(conversions.flatMap { [$0.input, $0.output] })).sorted()

    struct Converted { let c: Conversion; let value: Int; let sellNow: Bool; let orderCost: Int?; let byOrder: Int?; let nowCost: Int?; let now: Int?
        var best: Int { max(byOrder ?? .min, now ?? .min) } }

    /// One conversion in one market. nil when the output has no fresh price or neither way pays.
    static func convert(_ c: Conversion, cell: (String) -> MarketPane.Cell, tax: Double, maxAge: TimeInterval, now: Date) -> Converted? {
        func fresh(_ p: Int?, _ at: Date?) -> Int? { p.flatMap { p in at.flatMap { now.timeIntervalSince($0) <= maxAge ? p : nil } } }
        let i = cell(c.input), o = cell(c.output)
        let instant = fresh(o.buy, o.buyAt).map { Double($0) * (1 - tax) }
        let listed = fresh(o.sell, o.sellAt).map { Double($0 - 1) * (1 - tax - listingFee) }
        guard let each = [instant, listed].compactMap({ $0 }).max() else { return nil }
        let value = Int(each * c.outCount)
        let orderCost = fresh(i.buy, i.buyAt).map { Int(Double(($0 + 1) * c.inCount) * (1 + listingFee)) }
        let nowCost = fresh(i.sell, i.sellAt).map { $0 * c.inCount }
        let byOrder = orderCost.map { value - $0 }, nowP = nowCost.map { value - $0 }
        guard max(byOrder ?? 0, nowP ?? 0) > 0 else { return nil }
        return Converted(c: c, value: value, sellNow: instant.map { $0 >= (listed ?? 0) } ?? false, orderCost: orderCost, byOrder: byOrder, nowCost: nowCost, now: nowP)
    }

    // MARK: farming

    struct Advice { let raw: String; let rawPrice: Int?; let rawCity: String?; let plain: Int?; let focus: Int?; let perFocus: Double?; let soldIn: String?; let verdict: String }
    /// Refining without focus is worth the trip and the clicks from this much per craft (owner, 2026-11-29).
    static let refineWorth = 150
    /// Focus on refining beats island watering (15-20 silver per focus) only from about here.
    static let focusWorth = 10.0

    /// Silver per raw unit that refining adds over selling the raw unit to the best buy order.
    static func advise(_ r: Recipe, cells: (String, String) -> MarketPane.Cell, cities: [String], bonus: String, tax: Double, stationPrice: Int, now: Date) -> Advice? {
        let day: TimeInterval = 86_400
        func bestBuy(_ id: String) -> (Int, String)? {
            cities.compactMap { c -> (Int, String)? in
                let x = cells(id, c)
                guard let b = x.buy, let at = x.buyAt, now.timeIntervalSince(at) <= day else { return nil }
                return (b, c)
            }.max { $0.0 < $1.0 }
        }
        let raw = bestBuy(r.raw)
        var lowerPrice = 0
        if let l = r.lower, r.lowerCount > 0 {
            let x = cells(l, bonus)
            if let s = x.sell, let at = x.sellAt, now.timeIntervalSince(at) <= day { lowerPrice = s } else { lowerPrice = -1 }
        }
        guard let rawPrice = raw?.0, let sale = bestBuy(r.refined), lowerPrice >= 0 else {
            return Advice(raw: r.raw, rawPrice: raw?.0, rawCity: raw?.1, plain: nil, focus: nil, perFocus: nil, soldIn: nil, verdict: "No data")
        }
        let (out, soldIn) = sale
        let station = Double(r.value) * 0.1125 * Double(stationPrice) / 100
        func perRaw(_ rr: Double) -> Int {
            let cost = Double(r.rawCount * rawPrice + r.lowerCount * lowerPrice) * (1 - rr)
            return Int((Double(out) * (1 - tax) - cost - station) / Double(r.rawCount))
        }
        let plain = perRaw(returnPlain), focus = perRaw(returnFocus)
        // what focus adds over the better of selling raw and refining without it.
        // Check (2026-11-29 prices): T5 fiber 370, T4 cloth 265, T5 cloth 1023, 4% tax -> +37 per raw
        // (+112 per craft) without focus, 2.5 silver per focus; matches the owner's own refining.
        let perFocus = Double((focus - max(plain, 0)) * r.rawCount) / Double(r.focus)
        let verdict = plain * r.rawCount >= refineWorth ? "Refine" : perFocus >= focusWorth ? "Refine with focus" : "Sell raw"
        return Advice(raw: r.raw, rawPrice: rawPrice, rawCity: raw?.1, plain: plain, focus: focus, perFocus: perFocus, soldIn: soldIn, verdict: verdict)
    }
}
