import Foundation

/// What albion-agent prints, one JSON line per change (src/session.rs `View`).
struct GameView: Decodable {
    struct Resource: Decodable, Hashable { let kind: String; let tier: Int; let amount: Int }
    struct Spawn: Decodable, Hashable { let band: String; let kind: String; let tier: Int; let amount: Int }
    struct Profile: Decodable { let tier: Int; let biome: String; let safety: String; let resources: [Resource]; let spawns: [Spawn]? }
    struct Zone: Decodable { let id: String; let name: String; let profile: Profile? }
    struct Item: Decodable, Hashable { let id: String; let name: String; let tier: Int?; let count: Int }
    struct Suggestion: Decodable { let item: String; let kind: String; let tier: Int; let abundance: Double; let city: String; let price: Int }
    struct Path: Decodable, Hashable {
        let kind: String           // raw | raw-here | refine
        let sell_city: String
        let refine_city: String?
        let units: Int
        let unit_price: Int
        let how: String?
        let spike: Bool?
        let volume: Int?
        let bought: Int
        let bought_price: Int
        let fee: Int
        let focus: Int
        let return_rate: Double?
        let travel: Int?
        let net: Int
        let best: Bool
    }
    struct Plan: Decodable, Hashable {
        let id: String
        let tier: Int?
        let item: String
        let count: Int
        let paths: [Path]
        let missing: [String]
        let age_min: Int?
    }

    let capture: String
    let tracking: Bool
    let player: String?
    let zone: Zone?
    let route: [String]
    let seconds: Int
    let fame: Int
    let fame_per_hour: Int?
    let silver_delta: Int?
    let looted_silver: Int
    let gathered: [Item]
    let looted: [Item]
    let premium_gathered: [Item]?
    let premium_gathered_value: Int?
    let today: Today?
    let walk: Walk?
    let periods: Periods?
    let bank: [Item]?
    let bank_value: Int?
    struct Period: Decodable { let sessions: Int; let seconds: Int; let units: Int; let value: Int?; let fame: Int; let kill_fame: Int; let looted_silver: Int; let per_hour: Int?; let fame_per_hour: Int?; let wallet: Int }
    struct Periods: Decodable { let session: Period; let today: Period; let week: Period }
    struct Walk: Decodable { let to: String; let safe: Leg?; let fast: Leg? }
    struct Leg: Decodable { let steps: [WalkStep]; let at: Int?; let next: String? }
    struct WalkStep: Decodable { let name: String; let safety: String }
    struct TownDay: Decodable, Hashable { let name: String; let wallet: Int; let bag: Int? }
    struct Today: Decodable { let units: Int; let town_gain: Int; let banked: Int?; let towns: [String]?; let town_visits: [TownDay]?; let island_visits: Int; let island_minutes: Int; let runs: Int; let silver: Int?
        let island_wallet: Int?; let island_bag: [Item]?; let market_in: Int?; let market_out: Int? }
    let warning: String?
    let chill_candidates: [ZoneRef]?
    let advice: Advice?
    struct Advice: Decodable { let resource: String; let style: String; let home: String; let bonus_city: String; let zones: [ZoneRef]; let ladder: [Rung] }
    struct Rung: Decodable, Hashable { let tier: Int; let refined: String; let crafts: Int; let raw_needed: Int; let lower_needed: Int
        let raw: String; let raw_price: Int; let lower: String?; let lower_price: Int; let capital: Int; let gain: Int
        /// Per craft (the run planner sizes runs to your focus and typed prices with these).
        let focus_per_craft: Int; let raw_count: Int; let lower_count: Int; let return_rate: Double
        let sell_price: Int; let sell_net: Double; let fee_per_craft: Double; let seen: Int
        /// Silver still to spend after what you own (bank + bag) of the raw and lower tier.
        func toBuy(_ v: GameView) -> Int {
            let own = (v.bank ?? []) + (v.inventory ?? [])
            func have(_ id: String?) -> Int { own.filter { $0.id == id }.reduce(0) { $0 + $1.count } }
            return max(0, raw_needed - have(raw)) * raw_price + max(0, lower_needed - have(lower)) * lower_price
        }
    }
    struct ZoneRef: Decodable, Hashable { let id: String; let name: String; let tier: Int; let hops: Int }
    let time_split: TimeSplit?
    let history: [SessionRow]?
    struct TimeSplit: Decodable { let field: Int; let town: Int; let instance: Int; let other: Int; let harvesting: Int; let town_fame: Int
        let town_wallet: Int?; let field_wallet: Int?; let instance_wallet: Int? }
    let runs: [Run]?
    struct Run: Decodable, Hashable {
        let name: String; let start: Int; let seconds: Int; let kills: Int; let kill_fame: Int; let other_fame: Int; let loot_silver: Int; let wallet: Int?
    }
    struct SessionRow: Decodable, Hashable {
        let start: Int; let seconds: Int; let field: Int; let units: Int; let gathered_value: Int?
        let kill_fame: Int; let fame: Int; let looted_silver: Int; let estimated: Int?; let wallet: Int?; let premium: Bool
    }
    let premium: Bool?
    let suggestion: Suggestion?
    let plans: [Plan]
    /// The bank's raw stacks with the same paths as the bag's, from your home city.
    let bank_plans: [Plan]?
    let prices_age_min: Int?
    let station_price: Int
    let price_error: String?
    let recording: String?
    let record_armed: Bool?
    let zones_summary: [ZoneSummary]
    let here_before: ZoneSummary?
    struct VisitRow: Decodable, Hashable { let from: Int; let seconds: Int; let units: Int; let value: Int?; let per_hour: Int?; let live: Bool }
    let here_visits: [VisitRow]?
    let bag: Bag?
    let map: MapData?
    let bag_source: String
    let node: Node?
    let nearby: [Nearby]

    struct NearbyResource: Decodable, Hashable { let kind: String; let tier: Int }
    struct Nearby: Decodable, Hashable {
        let id: String; let name: String; let hops: Int; let tier: Int; let biome: String; let safety: String
        let top: NearbyResource?; let value: Double; let vs_here: Double?; let own_per_hour: Int?
    }

    struct Node: Decodable {
        let kind: String; let tier: Int; let enchant: Int; let charges: Int; let item: String; let name: String?
        let per_swing: Double?; let units_left: Int?; let city: String?; let price: Int?; let value_left: Int?
    }
    let inventory: [Item]?
    let city: String?
    let trades: [Trade]
    let pve: [PveZone]
    let pve_best: [PveZone]
    let loot_sale: [LootSale]

    struct PveZone: Decodable, Hashable {
        let id: String; let name: String; let tier: Int?; let safety: String?; let visits: Int; let seconds: Int
        let fame: Int; let fame_per_hour: Int?; let kills: Int; let other_fame: Int?; let fame_per_kill: Int?; let loot_silver: Int; let loot_value: Int?; let loot_per_hour: Int?
    }
    struct LootSale: Decodable, Hashable {
        let id: String; let name: String; let tier: Int?; let count: Int; let city: String; let price: Int; let total: Int; let age_min: Int
    }

    struct Trade: Decodable, Hashable {
        let id: String; let name: String; let tier: Int; let enchant: Int
        let buy_city: String; let buy: Int; let sell_city: String; let how: String; let sell: Int
        let net: Int; let roi: Double; let net_per_kg: Double; let kg: Double; let teleport: Int?; let volume: Int?; let hops: Int?; let safe_hops: Int?; let age_min: Int
    }

    struct MapPoint: Decodable, Hashable { let x: Double; let y: Double; let kind: String; let tier: Int; let enchant: Int?; let amount: Int; let now: Bool }
    struct MapData: Decodable { let bounds: [Double]; let me: [Double]?; let points: [MapPoint] }

    struct ZoneSummary: Decodable, Hashable {
        let id: String; let name: String; let tier: Int?; let visits: Int; let seconds: Int
        let fame: Int; let silver: Int?; let silver_per_hour: Int?; let gathered: [Item]
    }
    struct BagStep: Decodable, Hashable {
        let item: String; let tier: Int?; let action: String; let city: String; let sell_city: String; let net: Int; let gain: Int
    }
    struct Bag: Decodable { let total: Int; let raw_total: Int; let steps: [BagStep] }

    struct FocusUse: Decodable, Hashable {
        let raw: String; let refined: String; let name: String; let tier: Int; let enchant: Int
        let buy_city: String; let raw_price: Int; let lower: String?; let lower_city: String?; let lower_price: Int
        let refine_city: String; let sell_city: String; let sell_price: Int; let how: String?; let spike: Bool?; let volume: Int?; let focus_per_craft: Int
        let silver_per_focus: Double; let crafts: Int; let raw_needed: Int; let lower_needed: Int
        let cost: Int; let travel: Int?; let profit: Int; let focus_gain: Int; let age_min: Int
    }
    struct PremiumInfo: Decodable {
        let active: Bool; let days_left: Int?; let gold_price: Int?; let gold_cost: Int; let cost_silver: Int?
        let hours: Double; let sessions: Int; let measured: Bool
        let gather_bonus: Int; let loot_bonus: Int; let tax_bonus: Int; let fame_bonus: Int; let per_hour: Int?
        let focus_budget: Int; let focus_max_tier: Int; let focus_tier_auto: Bool; let focus_daily: Int?; let month_value: Int?; let break_even_hours: Int?
        let focus: [FocusUse]
    }
    let premium_info: PremiumInfo?
    struct Journal: Decodable, Hashable {
        let tier: Int; let fame: Int; let empty: Int; let empty_city: String; let full: Int; let full_city: String; let profit: Int; let per_kfame: Int
    }
    let journals: [Journal]?
    /// What the game's market window showed (live), newest first.
    struct LiveQuote: Decodable, Hashable { let item: String; let city: String; let sell: Int?; let sell_amount: Int; let buy: Int?; let buy_amount: Int; let seen: Int }
    let market: [LiveQuote]?
    /// The player's own market orders, by city, from each city's "My Orders" list when last opened.
    struct MyOrder: Decodable, Hashable, Identifiable { let id: Int; let item: String; let quality: Int; let city: String; let sell: Bool; let price: Int; let amount: Int; let placed: Int; let expires: String; let seen: Int }
    let my_orders: [MyOrder]?
    let bank_kg: Double?
    /// [focus left, epoch seconds]: the newest the game sent (only when focus changes).
    let focus: [Double]?
    /// Highest tier of your resource the Destiny Board lets you refine (nil until a map change).
    let refine_max: Int?
    struct Unlock: Decodable, Hashable { let kind: String; let tier: Int; let fame: Double; let needed: Double }
    /// The next gathering and refining tier still to open, with its fame (Destiny Board).
    let unlocks: [Unlock]?
    /// [island, elsewhere]: focus spent today watering vs refining.
    let focus_today: [Double]?
    struct Crop: Decodable, Hashable {
        let seed: String; let product: String; let tier: Int; let product_net: Double; let product_city: String
        let seed_price: Int; let back: Double; let back_watered: Double; let per_plant: Double; let per_plant_watered: Double
    }
    let farm: [Crop]?
}

/// Runs the bundled albion-agent as a child process and publishes its latest view.
/// The agent decodes the game traffic as this user; root only forwards frames (albion-capture).
@MainActor
final class Agent: ObservableObject {
    static let shared = Agent()

    @Published private(set) var view: GameView?
    @Published private(set) var problem: String?

    private var process: Process?
    private var input: FileHandle?

    func start() {
        guard process == nil else { return }
        let res = Bundle.main.resourceURL!
        let state = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("AlbionCompanion")
        var args = ["--data", res.appendingPathComponent("data").path]
        // ALBION_REPLAY=/path/capture.pcap: replay a capture at its own pace (no game, no root),
        // without touching the saved session.
        if let replay = ProcessInfo.processInfo.environment["ALBION_REPLAY"] {
            args += ["--replay", replay, "--pace"]
        } else {
            args += ["--state", state.path]
        }
        let p = Process()
        p.executableURL = res.appendingPathComponent("albion-agent")
        p.arguments = args
        let out = Pipe(), inp = Pipe(), err = Pipe()
        p.standardOutput = out
        p.standardInput = inp
        p.standardError = err
        input = inp.fileHandleForWriting

        let lines = LineBuffer()
        out.fileHandleForReading.readabilityHandler = { [weak self] h in
            for line in lines.take(h.availableData) {
                if let v = try? JSONDecoder().decode(GameView.self, from: line) {
                    Task { @MainActor in self?.view = v; self?.problem = nil }
                }
            }
        }
        err.fileHandleForReading.readabilityHandler = { [weak self] h in
            let text = String(decoding: h.availableData, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { return }
            Task { @MainActor in self?.problem = text }
        }
        p.terminationHandler = { [weak self] proc in
            Task { @MainActor in
                guard let self else { return }
                self.process = nil
                if proc.terminationStatus != 0 {
                    self.problem = self.problem ?? "albion-agent stopped (\(proc.terminationStatus))"
                    try? await Task.sleep(for: .seconds(3))
                    self.start()
                }
            }
        }
        do {
            try p.run()
            process = p
            sendStation()
            sendPremiumGold()
            sendTeleportG()
            sendFocusCut()
            sendProfile()
            sendFocusTier()
        } catch {
            problem = "albion-agent could not start: \(error.localizedDescription)"
        }
    }

    /// Refining station price (silver per 100 nutrition) from the settings; 0 = fee not counted.
    func sendStation() {
        let n = max(0, UserDefaults.standard.integer(forKey: "stationPrice"))
        input?.write(Data("station \(n)\n".utf8))
    }

    /// Gold for 30 days of premium (Settings; 0 or unset = the agent's default, 3,750, unverified).
    func sendPremiumGold() {
        let n = UserDefaults.standard.integer(forKey: "premiumGold")
        if n > 0 { input?.write(Data("premiumgold \(n)\n".utf8)) }
    }

    /// Teleport fee multiplier (Settings; unset = the agent's 1.156, an unverified example).
    func sendTeleportG() {
        let g = UserDefaults.standard.double(forKey: "teleportG")
        if g > 0 { input?.write(Data("teleportg \(g)\n".utf8)) }
    }

    /// Specialisation focus reduction in percent (Settings; 0 = none).
    /// The player's profile (Settings › Profile) as one JSON line.
    func sendProfile() {
        let p = Profile.current
        let json = (try? JSONSerialization.data(withJSONObject: ["resource": p.resource, "style": p.style, "home": p.home, "server": p.server, "risk": p.risk,
                                                                          "premium": p.premium == "auto" ? NSNull() : (p.premium == "yes") as Any,
                                                                          "walk": UserDefaults.standard.bool(forKey: "profileWalk")])) ?? Data()
        input?.write(Data("profile ".utf8) + json + Data("\n".utf8))
    }

    func sendFocusCut() {
        let p = UserDefaults.standard.double(forKey: "focusCut")
        if p >= 0, p < 100 { input?.write(Data("focusmult \(1 - p / 100)\n".utf8)) }
    }

    /// Highest raw tier for the focus planner (Settings; 0 = highest tier gathered).
    func sendFocusTier() {
        input?.write(Data("focustier \(max(0, UserDefaults.standard.integer(forKey: "focusTier")))\n".utf8))
    }

    /// Starts or stops the agent's own recording of the game traffic (for finding new event
    /// codes): ~/Library/Application Support/AlbionCompanion/captures/<date>.pcap.
    func setRecording(_ on: Bool) {
        guard on else { input?.write(Data("record off\n".utf8)); return }
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("AlbionCompanion/captures")
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM-dd-HHmm"
        input?.write(Data("record \(dir.appendingPathComponent("game-\(f.string(from: Date())).pcap").path)\n".utf8))
    }

    /// Arms (or disarms) the agent to record the next solo dungeon or island visit by itself.
    func armRecording(_ on: Bool) {
        let dir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("AlbionCompanion/captures")
        input?.write(Data((on ? "record arm \(dir.path)\n" : "record disarm\n").utf8))
    }

    /// Ends the current session; the agent archives it and starts a new one.
    func restartSession() {
        input?.write(Data("restart\n".utf8))
    }
}

/// Splits a byte stream into lines. FileHandle calls its readabilityHandler serially, so the
/// buffer is only ever touched from one queue at a time.
final class LineBuffer: @unchecked Sendable {
    private var pending = Data()

    func take(_ chunk: Data) -> [Data] {
        pending.append(chunk)
        var out: [Data] = []
        while let nl = pending.firstIndex(of: 0x0A) {
            out.append(Data(pending[pending.startIndex..<nl]))
            pending.removeSubrange(pending.startIndex...nl)
        }
        return out
    }
}
