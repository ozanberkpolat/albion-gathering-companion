import Foundation

/// The player's profile (Settings › Profile): what you gather, how, from where. The agent turns
/// it into advice; the app turns the style into the daily tasks.
struct Profile {
    var resource: String  // FIBER WOOD HIDE ORE ROCK
    var style: String     // sell refine haul chill
    var home: String
    var server: String    // europe west east
    var risk: String      // blue yellow red
    var premium: String   // auto yes no

    static let resources = [("FIBER", "Fiber"), ("WOOD", "Wood"), ("HIDE", "Hide"), ("ORE", "Ore"), ("ROCK", "Stone")]
    static let styles = [("sell", "Gather and sell raw"), ("refine", "Refine with focus"), ("haul", "Bank and haul"), ("chill", "Chill (half an eye)")]
    static let cities = ["Thetford", "Lymhurst", "Martlock", "Fort Sterling", "Bridgewatch"]
    static let servers = [("europe", "Europe"), ("west", "Americas"), ("east", "Asia")]

    static var current: Profile {
        let d = UserDefaults.standard
        return Profile(resource: d.string(forKey: "profileResource") ?? "FIBER", style: d.string(forKey: "profileStyle") ?? "sell",
                       home: d.string(forKey: "profileHome") ?? "Thetford", server: d.string(forKey: "profileServer") ?? "europe",
                       risk: d.string(forKey: "profileRisk") ?? "yellow", premium: d.string(forKey: "profilePremium") ?? "auto")
    }

    /// "fiber", "stone": for sentences.
    var noun: String { (Profile.resources.first { $0.0 == resource }?.1 ?? resource).lowercased() }
}
