import SwiftUI

/// Market page (owner, 2026-11-29): a watchlist of items across the royal cities. Two sources:
/// live = what the game's market window showed you (read from traffic by the agent, exact and
/// current), public = the Albion Data Project (what other players' clients uploaded, minutes to
/// hours old; the age is shown). A live quote wins while it is the newer one.
struct MarketPane: View {
    let view: GameView
    @AppStorage("marketWatch") private var watchRaw = MarketPane.defaultWatch
    @AppStorage("profileServer") private var server = "europe"
    @State private var query = ""
    @State private var book: [Key: Cell] = [:]
    @State private var volume: [Key: Int] = [:]
    @State private var fetched: Date?
    @State private var error: String?
    @State private var sortCity: String?

    struct Key: Hashable { let item: String; let city: String }
    struct Cell { var sell: Int?; var sellAt: Date?; var buy: Int?; var buyAt: Date?; var live = false }

    static let defaultWatch = ["T4_FIBER", "T4_FIBER_LEVEL1@1", "T4_FIBER_LEVEL2@2", "T5_FIBER", "T5_FIBER_LEVEL1@1", "T5_FIBER_LEVEL2@2",
                               "T6_FIBER", "T4_CLOTH", "T5_CLOTH", "T2_BEAN", "T2_FARM_BEAN_SEED", "T4_FARM_TURNIP_SEED"].joined(separator: ",")

    private var watch: [String] { watchRaw.split(separator: ",").map(String.init) }
    static let allCities = ["Thetford", "Lymhurst", "Martlock", "Fort Sterling", "Bridgewatch", "Caerleon"]
    private var cities: [String] {
        let all = Self.allCities
        let home = Profile.current.home
        return all.contains(home) ? [home] + all.filter { $0 != home } : all
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            header
            search
            if let error { Text(error).font(.caption).foregroundStyle(Theme.A.bad) }
            orders
            table
            Text("Live: what your market window showed, exact. Public: Albion Data Project uploads from other players, with their age. Tap a city to sort by its buy order. Prices are quality normal.")
                .font(.caption).foregroundStyle(Theme.A.muted)
        }
        .task(id: watchRaw + server + orderIds.joined()) {
            while !Task.isCancelled {
                await refresh()
                try? await Task.sleep(for: .seconds(300))
            }
        }
    }

    private var header: some View {
        HStack {
            SectionTitle(text: "Market")
            Spacer()
            if let fetched {
                Text("Public data fetched \(fetched.formatted(.relative(presentation: .named)))").font(.caption).foregroundStyle(Theme.A.muted)
            }
            Button("Refresh") { Task { await refresh() } }
        }
    }

    // MARK: your orders

    private var mine: [GameView.MyOrder] { view.my_orders ?? [] }
    private var orderIds: [String] { Array(Set(mine.map(\.item))).sorted() }

    /// Your open orders in every city, as each city's "My Orders" list last showed them, against
    /// the market now: a sell order above the cheapest one waits behind it.
    @ViewBuilder private var orders: some View {
        if mine.isEmpty {
            Text("Your orders: none seen yet. Place a sell order, or open My Orders in a city's market once, and they show here for every city.")
                .foregroundStyle(Theme.A.muted).card()
        } else {
            let left = mine.filter(\.sell).reduce(0) { $0 + $1.price * $1.amount }
            VStack(alignment: .leading, spacing: 8) {
                Text("Your orders: \(mine.count), sell orders worth \(formatted(left)) still open").font(.body.weight(.semibold)).foregroundStyle(Theme.A.ink)
                Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 6) {
                    GridRow {
                        ForEach(["City", "Item", "Order", "Sold", "Left worth", "Market now", "Ends", "Checked"], id: \.self) {
                            Text($0).font(.caption.weight(.semibold)).foregroundStyle(Theme.A.muted)
                        }
                    }
                    ForEach(mine) { o in
                        let c = PublicPrices.merged(book, view, o.item, o.city)
                        let ends = PublicPrices.date(o.expires)
                        GridRow {
                            Text(o.city).foregroundStyle(Theme.A.ink)
                            itemLabel(o.item)
                            Text("\(o.sell ? "Sell" : "Buy") \(formatted(o.price))").monospacedDigit()
                            Text("\(formatted(o.placed - o.amount)) of \(formatted(o.placed))").monospacedDigit().foregroundStyle(o.placed > o.amount ? Theme.A.good : Theme.A.muted)
                            Text(formatted(o.price * o.amount)).monospacedDigit()
                            status(o, c)
                            Text(ends.map { $0.formatted(.relative(presentation: .named)) } ?? "–").foregroundStyle(Theme.A.muted)
                            Text(Date(timeIntervalSince1970: TimeInterval(o.seen)).formatted(.relative(presentation: .named))).foregroundStyle(Theme.A.muted)
                        }
                        .font(.caption)
                    }
                }
                Text("A sell order shows here as soon as you place it. Each city's list is read again when you open My Orders in its market (the game shows one city at a time): that fills in Sold and Ends, and drops what sold out or you cancelled. Sold counts from the first time the app saw the order. Market now is the cheapest sell order (for a buy order: the best buy order) in that city, live or public with its age; one at your own price may be yours.")
                    .font(.caption).foregroundStyle(Theme.A.muted)
            }
            .card()
        }
    }

    private func status(_ o: GameView.MyOrder, _ c: Cell) -> some View {
        let best = o.sell ? c.sell : c.buy
        let (text, color): (String, Color) = switch best {
        case nil: ("no data", Theme.A.muted)
        case let p? where o.sell ? p < o.price : p > o.price: ("\(formatted(p)), \(o.sell ? "undercut" : "outbid")", Theme.A.bad)
        case let p?: ("\(formatted(p)), yours is best", Theme.A.good)
        }
        return Text(text).monospacedDigit().foregroundStyle(color)
    }

    // MARK: search and watchlist

    private var search: some View {
        VStack(alignment: .leading, spacing: 6) {
            TextField("Add an item: name or id (hemp, T5_FIBER, bean seed)", text: $query)
                .textFieldStyle(.roundedBorder)
            let hits = ItemCatalog.shared.search(query, limit: 12)
            if !hits.isEmpty {
                Card {
                    ForEach(hits, id: \.id) { it in
                        Button {
                            if !watch.contains(it.id) { watchRaw = (watch + [it.id]).joined(separator: ",") }
                            query = ""
                        } label: {
                            Row { itemLabel(it.id) } trailing: {
                                Text(watch.contains(it.id) ? "On the list" : "Add").font(.caption.weight(.semibold)).foregroundStyle(Theme.A.gold)
                            }
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        Divider()
                    }
                }
            }
        }
    }

    private func itemLabel(_ id: String) -> some View {
        HStack(spacing: 6) {
            TierBadge(tier: Int(id.dropFirst().prefix(1)), enchant: enchantOf(id))
            Text(ItemCatalog.shared.name(id)).foregroundStyle(Theme.A.ink)
        }
    }

    // MARK: table

    private var rows: [String] {
        guard let c = sortCity else { return watch }
        return watch.sorted { (merged($0, c).buy ?? -1) > (merged($1, c).buy ?? -1) }
    }

    private var table: some View {
        ScrollView(.horizontal) {
            Grid(alignment: .leading, horizontalSpacing: 14, verticalSpacing: 8) {
                GridRow {
                    Text("Item").font(.caption.weight(.semibold)).foregroundStyle(Theme.A.muted)
                    ForEach(cities, id: \.self) { c in
                        Button { sortCity = sortCity == c ? nil : c } label: {
                            Text(c + (sortCity == c ? " ▾" : "")).font(.caption.weight(.semibold))
                                .foregroundStyle(sortCity == c ? Theme.A.gold : Theme.A.muted)
                        }
                        .buttonStyle(.plain)
                    }
                    Text("")
                }
                Divider()
                ForEach(rows, id: \.self) { id in
                    let bestBuy = cities.compactMap { merged(id, $0).buy }.max()
                    let bestSell = cities.compactMap { merged(id, $0).sell }.min()
                    GridRow {
                        itemLabel(id).frame(minWidth: 200, alignment: .leading)
                        ForEach(cities, id: \.self) { c in cell(id, c, bestBuy: bestBuy, bestSell: bestSell) }
                        Button { watchRaw = watch.filter { $0 != id }.joined(separator: ",") } label: { Image(systemName: "xmark") }
                            .buttonStyle(.plain).foregroundStyle(Theme.A.muted).help("Remove from the list")
                    }
                    Divider()
                }
            }
            .padding(14)
        }
        .background(Theme.A.card, in: RoundedRectangle(cornerRadius: 10))
        .overlay(RoundedRectangle(cornerRadius: 10).stroke(Theme.A.edge))
    }

    private func cell(_ id: String, _ city: String, bestBuy: Int?, bestSell: Int?) -> some View {
        let m = merged(id, city)
        return VStack(alignment: .leading, spacing: 1) {
            Text(m.sell.map { formatted($0) } ?? "–")
                .font(.body.weight(.semibold)).monospacedDigit()
                .foregroundStyle(m.sell != nil && m.sell == bestSell ? Theme.A.gold : Theme.A.ink)
            Text("buy " + (m.buy.map { formatted($0) } ?? "–"))
                .font(.caption).monospacedDigit()
                .foregroundStyle(m.buy != nil && m.buy == bestBuy ? Theme.A.good : Theme.A.muted)
            HStack(spacing: 3) {
                if m.live { Circle().fill(Theme.A.good).frame(width: 6, height: 6) }
                Text(age(m)).font(.caption2).foregroundStyle(stale(m) ? Theme.A.bad : Theme.A.muted)
                if let v = volume[Key(item: id, city: city)], v > 0 { Text("· \(compact(v))/day").font(.caption2).foregroundStyle(Theme.A.muted) }
            }
        }
        .frame(minWidth: 90, alignment: .leading)
        .help("Gold: cheapest to buy. Green: best place to sell now (highest buy order). Green dot: seen in your market window.")
    }

    private func merged(_ id: String, _ city: String) -> Cell { PublicPrices.merged(book, view, id, city) }

    private func newest(_ c: Cell) -> Date? { [c.sellAt, c.buyAt].compactMap { $0 }.max() }

    private func age(_ c: Cell) -> String {
        guard let d = newest(c) else { return "no data" }
        let m = Int(-d.timeIntervalSinceNow / 60)
        if c.live && m < 1 { return "live now" }
        return m < 60 ? "\(m)m ago" : m < 48 * 60 ? "\(m / 60)h ago" : "\(m / 1440)d ago"
    }

    private func stale(_ c: Cell) -> Bool { newest(c).map { -$0.timeIntervalSinceNow > 6 * 3600 } ?? false }

    // MARK: public data (Albion Data Project)

    private func refresh() async {
        do {
            (book, volume) = try await PublicPrices.fetch(Array(Set(watch + orderIds)).sorted(), cities: cities, server: server)
            fetched = Date()
            error = nil
        } catch {
            self.error = "Public prices could not be fetched: \(error.localizedDescription)"
        }
    }
}

/// Albion Data Project prices (what other players' clients uploaded) for a few items, and the
/// units sold per day (last full day). Shared by the Market page and others.
enum PublicPrices {
    typealias Key = MarketPane.Key
    typealias Cell = MarketPane.Cell

    static func fetch(_ ids: [String], cities: [String], server: String, history: Bool = true) async throws -> ([Key: Cell], [Key: Int]) {
        guard !ids.isEmpty else { return ([:], [:]) }
        let host = "https://\(server).albion-online-data.com/api/v2/stats"
        let list = ids.joined(separator: ",").addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? ""
        let locs = cities.joined(separator: ",").addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? ""
        let (d, resp) = try await URLSession.shared.data(from: URL(string: "\(host)/prices/\(list).json?locations=\(locs)&qualities=1")!)
        if let code = (resp as? HTTPURLResponse)?.statusCode, code != 200 {
            throw URLError(.badServerResponse, userInfo: [NSLocalizedDescriptionKey: code == 429 ? "the Albion Data Project says too many requests; it tries again in a few minutes" : "HTTP \(code)"])
        }
        struct P: Decodable { let item_id: String; let city: String; let sell_price_min: Int; let sell_price_min_date: String; let buy_price_max: Int; let buy_price_max_date: String }
        var book: [Key: Cell] = [:]
        for p in try JSONDecoder().decode([P].self, from: d) {
            book[Key(item: p.item_id, city: p.city)] = Cell(sell: p.sell_price_min > 0 ? p.sell_price_min : nil, sellAt: p.sell_price_min > 0 ? date(p.sell_price_min_date) : nil,
                                                            buy: p.buy_price_max > 0 ? p.buy_price_max : nil, buyAt: p.buy_price_max > 0 ? date(p.buy_price_max_date) : nil)
        }
        var volume: [Key: Int] = [:]
        if history, let (h, _) = try? await URLSession.shared.data(from: URL(string: "\(host)/history/\(list).json?locations=\(locs)&qualities=1&time-scale=24")!) {
            struct H: Decodable { struct Pt: Decodable { let item_count: Int }; let location: String; let item_id: String; let data: [Pt] }
            if let hs = try? JSONDecoder().decode([H].self, from: h) {
                volume = Dictionary(hs.map { (Key(item: $0.item_id, city: $0.location), $0.data.dropLast().last?.item_count ?? 0) }, uniquingKeysWith: max)
            }
        }
        return (book, volume)
    }

    /// The public cell with the live quote (the game's market window) laid over it where newer.
    static func merged(_ book: [Key: Cell], _ v: GameView, _ id: String, _ city: String) -> Cell {
        var c = book[Key(item: id, city: city)] ?? Cell()
        guard let l = v.market?.first(where: { $0.item == id && $0.city == city }) else { return c }
        let at = Date(timeIntervalSince1970: TimeInterval(l.seen))
        if let s = l.sell, (c.sellAt ?? .distantPast) <= at { c.sell = s; c.sellAt = at; c.live = true }
        if let b = l.buy, (c.buyAt ?? .distantPast) <= at { c.buy = b; c.buyAt = at; c.live = true }
        return c
    }

    static func date(_ s: String) -> Date? {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withFullDate, .withTime, .withColonSeparatorInTime, .withDashSeparatorInDate]
        f.timeZone = TimeZone(identifier: "UTC")
        return f.date(from: String(s.prefix(19)))
    }
}

/// Item ids and names from the bundled data/items.txt ("  12: T4_FIBER    : Hemp").
struct ItemCatalog {
    struct Item { let id: String; let name: String }
    let items: [Item]
    let names: [String: String]

    static let shared: ItemCatalog = {
        let url = Bundle.main.resourceURL?.appendingPathComponent("data/items.txt")
        let text = url.flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""
        var seen = Set<String>(), items: [Item] = []
        for line in text.split(separator: "\n") {
            let f = line.split(separator: ":", maxSplits: 2).map { $0.trimmingCharacters(in: .whitespaces) }
            guard f.count == 3, !f[1].isEmpty, seen.insert(f[1]).inserted else { continue }
            items.append(Item(id: f[1], name: f[2]))
        }
        return ItemCatalog(items: items, names: Dictionary(items.map { ($0.id, $0.name) }, uniquingKeysWith: { a, _ in a }))
    }()

    func name(_ id: String) -> String { names[id] ?? id }

    /// Every word must appear in the name or id ("t5 fiber", "bean seed").
    func search(_ q: String, limit: Int) -> [Item] {
        let words = q.lowercased().split(separator: " ").map(String.init)
        guard !words.isEmpty else { return [] }
        return Array(items.lazy.filter { it in
            let hay = (it.id + " " + it.name).lowercased()
            return words.allSatisfy { hay.contains($0) }
        }.prefix(limit))
    }
}
