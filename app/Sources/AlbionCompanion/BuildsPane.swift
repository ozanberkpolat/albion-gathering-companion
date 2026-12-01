import SwiftUI

/// My builds (owner, 2026-12-01): gear sets to keep and shop for. Each slot holds an item id and
/// the abilities to pick; the page shows each item's cheapest sell order across the royal cities.
/// Kept in UserDefaults "builds"; the first launch gets the Dual Swords PvE build.
struct BuildsPane: View {
    @AppStorage("profileServer") private var server = "europe"
    @State private var builds: [Build] = Build.load()
    @State private var book: [MarketPane.Key: MarketPane.Cell] = [:]
    @State private var error: String?

    struct Slot: Codable, Hashable, Identifiable { var id = UUID(); var slot: String; var item: String; var skills: String }
    struct Build: Codable, Hashable, Identifiable {
        var id = UUID()
        var name: String
        var slots: [Slot]
        var notes: String

        static let key = "builds"
        static func load() -> [Build] {
            UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode([Build].self, from: $0) } ?? [pve]
        }
        static func save(_ b: [Build]) { UserDefaults.standard.set(try? JSONEncoder().encode(b), forKey: key) }
        static func empty() -> Build {
            Build(name: "New build", slots: ["Weapon", "Head", "Armor", "Shoes", "Cape", "Food", "Potion"].map { Slot(slot: $0, item: "", skills: "") }, notes: "")
        }
        /// Metabattle "Dual Swords Open World PvP Build" (corrupted dungeons too), Elder's items
        /// taken down to 4.1 (same item power as 5.0, cheaper; owner's budget, 2026-12-01); the weapon is 5.1 (owner bought it the same day, keeps the 4.1 for risky zones).
        static let pve = Build(name: "PvE build", slots: [
            Slot(slot: "Weapon", item: "T5_2H_DUALSWORD@1", skills: "Q Heroic Strike · W Splitting Slash (Parry Strike up close) · E Spinning Blades · passive Deep Cuts"),
            Slot(slot: "Head", item: "T4_HEAD_CLOTH_HELL@1", skills: "Purge (strips a fleeing target's buffs) · passive Aggression"),
            Slot(slot: "Armor", item: "T4_ARMOR_LEATHER_SET1@1", skills: "Bloodlust (heal, more with a potion) · passive Balanced Mind"),
            Slot(slot: "Shoes", item: "T5_SHOES_LEATHER_SET1", skills: "a run ability · a defensive passive (Soldier Boots in the source)"),
            Slot(slot: "Cape", item: "T4_CAPEITEM_FW_THETFORD@1", skills: "chain lightning on auto attacks (fixed)"),
            Slot(slot: "Food", item: "T4_MEAL_STEW", skills: "Beef Stew in the source; Cabbage Soup instead"),
            Slot(slot: "Potion", item: "T4_POTION_HEAL", skills: "Major Healing Potion in the source"),
        ], notes: "Fight: Heroic Strike x3, Splitting Slash to root, Spinning Blades in, keep hitting, Purge when it runs. Mobs: pull a pack, Spinning Blades into it, Heroic Strike; Bloodlust when low. Quality: Normal, Good or Outstanding when within 10%. Source: metabattle.com/albion/Dual_Swords_Open_World_PvP_Build (Sep 2025, before the Aug 2026 resilience change).")
    }

    private var ids: [String] { Array(Set(builds.flatMap { $0.slots.map(\.item) }.filter { !$0.isEmpty })).sorted() }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack {
                SectionTitle(text: "My builds")
                Spacer()
                Button("New build") { builds.append(.empty()) }
            }
            if let error { Text(error).font(.caption).foregroundStyle(Theme.A.bad) }
            ForEach($builds) { $b in card($b) }
            Text("Item ids as the Market page uses them (T4_2H_DUALSWORD@1 = 4.1). Cheapest is the lowest sell order in a royal city or Caerleon, normal quality, from the public data with its age.")
                .font(.caption).foregroundStyle(Theme.A.muted)
        }
        .onChange(of: builds) { _, b in Build.save(b) }
        .task(id: ids.joined() + server) {
            do {
                (book, _) = try await PublicPrices.fetch(ids, cities: MarketPane.allCities, server: server, history: false)
                error = nil
            } catch { self.error = "Public prices could not be fetched: \(error.localizedDescription)" }
        }
    }

    private func cheapest(_ id: String) -> (Int, String, Date?)? {
        MarketPane.allCities.compactMap { c in book[MarketPane.Key(item: id, city: c)].flatMap { x in x.sell.map { ($0, c, x.sellAt) } } }.min { $0.0 < $1.0 }
    }

    private func card(_ b: Binding<Build>) -> some View {
        let total = b.wrappedValue.slots.compactMap { cheapest($0.item)?.0 }.reduce(0, +)
        return VStack(alignment: .leading, spacing: 10) {
            HStack {
                TextField("Name", text: b.name).font(.title3.bold()).textFieldStyle(.plain)
                Spacer()
                Text("set about \(formatted(total))").monospacedDigit().foregroundStyle(Theme.silver)
                Button("Add slot") { b.wrappedValue.slots.append(Slot(slot: "Slot", item: "", skills: "")) }.buttonStyle(.link)
                Button("Delete build", role: .destructive) { builds.removeAll { $0.id == b.wrappedValue.id } }.buttonStyle(.link)
            }
            Grid(alignment: .leading, horizontalSpacing: 14, verticalSpacing: 8) {
                GridRow {
                    ForEach(["Slot", "Item", "Item id", "Abilities", "Cheapest", ""], id: \.self) {
                        Text($0).font(.caption.weight(.semibold)).foregroundStyle(Theme.A.muted)
                    }
                }
                ForEach(b.slots) { $s in
                    GridRow {
                        TextField("Slot", text: $s.slot).frame(width: 70)
                        HStack(spacing: 6) {
                            TierBadge(tier: Int(s.item.dropFirst().prefix(1)), enchant: enchantOf(s.item))
                            Text(s.item.isEmpty ? "–" : ItemCatalog.shared.name(s.item)).foregroundStyle(Theme.A.ink)
                        }
                        .frame(minWidth: 170, alignment: .leading)
                        TextField("T4_...", text: $s.item).frame(width: 190).font(.caption.monospaced())
                        TextField("Abilities", text: $s.skills).font(.caption)
                        Text(cheapest(s.item).map { "\(formatted($0.0)) \($0.1)" } ?? "–").monospacedDigit().font(.caption)
                        Button { b.wrappedValue.slots.removeAll { $0.id == s.id } } label: { Image(systemName: "minus.circle") }.buttonStyle(.plain).help("Remove slot")
                    }
                }
            }
            TextField("Notes", text: b.notes, axis: .vertical).font(.caption).foregroundStyle(Theme.A.muted).lineLimit(2...8)
        }
        .card()
    }
}
