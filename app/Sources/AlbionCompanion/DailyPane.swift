import SwiftUI

/// The day's checklist. Ticks by itself from the game (resource gathered, banked, a bonus-city
/// visit, an island visit); what the game does not tell (the daily challenge) is ticked by hand.
/// Hand ticks are kept per local day.
struct DailyTasks {
    struct Task: Identifiable { let id: String; let title: String; let detail: String; let auto: Bool? } // auto: nil = by hand only

    /// Tasks from the profile's style. Gathering is always there; selling raw, refining with
    /// focus in the bonus city, banking and hauling, or quiet gathering in a chill zone follow
    /// the style. The bonus-city task shows on the bonus days only (the 30,000 focus cap fills in
    /// 3 days).
    static func list(_ v: GameView) -> [Task] {
        let p = Profile.current
        let goal = UserDefaults.standard.object(forKey: "dailyFiber") as? Int ?? 300
        let t = v.today
        let units = t?.units ?? 0, banked = t?.banked ?? 0, gain = t?.town_gain ?? 0
        let bonus = v.advice?.bonus_city ?? "the bonus city"
        let inBonus = t?.towns?.contains(bonus) == true
        let earned = t?.town_visits?.first { $0.name == bonus }.map { "today \(townLine($0))" }
        var out = [Task(id: "fiber", title: "Gather \(formatted(goal)) \(p.noun)", detail: "\(formatted(units)) today", auto: units >= goal)]
        switch p.style {
        case "refine":
            if lymhurstDay {
                out.append(Task(id: "lymhurst", title: "Refine with focus in \(bonus), sell there", detail: earned ?? "53.9% return with focus", auto: inBonus))
            } else {
                out.append(Task(id: "sell", title: "Sell what you will not refine", detail: gain > 0 ? "wallet \(signed(gain)) in town" : "no sale seen yet", auto: gain > 0))
            }
        case "haul":
            out.append(Task(id: "bank", title: "Bank T4+ \(p.noun)", detail: banked > 0 ? "\(formatted(banked)) banked today" : "keep it for the haul day", auto: banked > 0))
            if lymhurstDay {
                out.append(Task(id: "lymhurst", title: "Walk it to \(bonus), refine with focus, sell there", detail: earned ?? "the route shows on this page", auto: inBonus))
            }
        case "chill":
            out.append(Task(id: "chill", title: "Gather in a chill zone", detail: "quiet, blue, few mobs", auto: nil))
        default:
            out.append(Task(id: "sell", title: "Sell it raw", detail: gain > 0 ? "wallet \(signed(gain)) in town" : "no sale seen yet", auto: gain > 0))
        }
        out.append(Task(id: "island", title: "Visit the island", detail: islandDetail(t), auto: (t?.island_visits ?? 0) > 0))
        out.append(Task(id: "challenge", title: "Daily Adventurer's Challenge", detail: "Activities › Adventurer's Challenge; tick by hand", auto: nil))
        return out
    }

    /// Weekdays (Calendar weekday numbers, 2 = Monday) set in Settings.
    static var lymhurstDays: Set<Int> {
        Set((UserDefaults.standard.string(forKey: "lymhurstDays") ?? "2,5").split(separator: ",").compactMap { Int($0) })
    }

    static var lymhurstDay: Bool { lymhurstDays.contains(Calendar.current.component(.weekday, from: Date())) }

    /// "+58k (wallet +40k, bag +18k)": what a town visit earned, unsold goods included.
    static func townLine(_ d: GameView.TownDay) -> String {
        let total = d.wallet + (d.bag ?? 0)
        guard let b = d.bag else { return "\(signed(total)) (wallet only)" }
        return "\(signed(total)) (wallet \(signed(d.wallet)), bag \(signed(b)))"
    }

    private static func islandDetail(_ t: GameView.Today?) -> String {
        guard let t, t.island_visits > 0 else { return "not yet today" }
        return "\(t.island_minutes) min today"
    }

    static var weekend: Bool { Calendar.current.isDateInWeekend(Date()) }

    static var dayKey: String {
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM-dd"
        return "daily-" + f.string(from: Date())
    }

    static func handDone() -> Set<String> { Set(UserDefaults.standard.stringArray(forKey: dayKey) ?? []) }

    static func toggle(_ id: String) {
        var s = handDone()
        if s.contains(id) { s.remove(id) } else { s.insert(id) }
        UserDefaults.standard.set(Array(s), forKey: dayKey)
    }

    static func done(_ task: Task, _ hand: Set<String>) -> Bool { task.auto == true || hand.contains(task.id) }
}

struct DailyPane: View {
    let view: GameView
    @State private var hand = DailyTasks.handDone()

    var body: some View {
        let tasks = DailyTasks.list(view)
        let n = tasks.filter { DailyTasks.done($0, hand) }.count
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .lastTextBaseline) {
                SectionTitle(text: DailyTasks.weekend ? "Today (weekend, optional)" : "Today")
                    .help("Ticks come from today's game data; click a row to tick it by hand. Resets at midnight. Phone play is not seen.")
                Text("\(n) / \(tasks.count)").font(.headline).foregroundStyle(n == tasks.count ? Theme.A.good : Theme.A.muted)
            }
            ForEach(tasks) { t in
                let done = DailyTasks.done(t, hand)
                Button {
                    // a tick the game gave cannot be taken back by hand; the rest toggles
                    if t.auto != true { DailyTasks.toggle(t.id); hand = DailyTasks.handDone() }
                } label: {
                    HStack(spacing: 12) {
                        Image(systemName: done ? "checkmark.circle.fill" : "circle")
                            .font(.title2).foregroundStyle(done ? Theme.A.good : Theme.A.muted)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(t.title).font(.headline).strikethrough(done, color: Theme.A.muted)
                            Text(t.detail).font(.caption).foregroundStyle(Theme.A.muted)
                        }
                        Spacer()
                    }
                    .card(done ? Theme.A.good.opacity(0.4) : nil, padding: 12)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(t.auto == true)
                .help(t.auto == true ? "Ticked from the game." : t.auto == nil ? "Click to tick by hand." : "Ticks by itself from the game; click to tick by hand.")
            }
        }
        .onAppear { hand = DailyTasks.handDone() }
    }
}
