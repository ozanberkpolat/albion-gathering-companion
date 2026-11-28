import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var agent: Agent
    @AppStorage("stationPrice") private var stationPrice = 0
    @AppStorage("premiumGold") private var premiumGold = 3750
    @AppStorage("focusTier") private var focusTier = 0
    @AppStorage("teleportG") private var teleportG = 1.156
    @AppStorage("focusCut") private var focusCut = 0.0
    @AppStorage("loginItem") private var loginItem = true
    @AppStorage("loginItemError") private var loginItemError: String?
    @AppStorage("dailyFiber") private var dailyFiber = 300
    @AppStorage("lymhurstDays") private var lymhurstDays = "2,5"
    @AppStorage("focusNote") private var focusNote = false
    @AppStorage("openWithAlbion") private var openWithAlbion = true
    @AppStorage("profileResource") private var resource = "FIBER"
    @AppStorage("profileStyle") private var style = "sell"
    @AppStorage("profileHome") private var home = "Thetford"
    @AppStorage("profileServer") private var server = "europe"
    @AppStorage("profileRisk") private var risk = "yellow"
    @AppStorage("profilePremium") private var premium = "auto"
    @AppStorage("routePref") private var routePref = "safe"
    @AppStorage("profileWalk") private var walk = false
    @AppStorage("carryKg") private var carryKg = 0

    var body: some View {
        Form {
            Section("Profile") {
                Picker("Resource", selection: $resource) { ForEach(Profile.resources, id: \.0) { Text($0.1).tag($0.0) } }
                Picker("Style", selection: $style) { ForEach(Profile.styles, id: \.0) { Text($0.1).tag($0.0) } }
                Picker("Home city", selection: $home) { ForEach(Profile.cities, id: \.self) { Text($0).tag($0) } }
                Picker("Server", selection: $server) { ForEach(Profile.servers, id: \.0) { Text($0.1).tag($0.0) } }
                Picker("Riskiest zone suggested", selection: $risk) {
                    Text("Blue").tag("blue"); Text("Yellow").tag("yellow"); Text("Red (full loot)").tag("red")
                }
                .help("Red zones are full loot: you lose your gear and bag when you die. Black zones are never suggested.")
                Picker("Premium", selection: $premium) {
                    Text("As the game says").tag("auto"); Text("Yes").tag("yes"); Text("No").tag("no")
                }
                .help("Premium halves the market tax (4% vs 8%) and gives 10,000 focus a day. Without it, the plans refine without focus.")
                Picker("Route preference", selection: $routePref) { Text("Safe (blue only)").tag("safe"); Text("Fast (within your risk)").tag("fast") }
                    .help("The Map page's route planner starts with this; you can switch there with one click.")
                Toggle("I walk between cities", isOn: $walk)
                    .help("On: selling or refining in another city costs no teleport fee (you walk there, as on haul days). Off: every city-to-city leg is priced as a teleport with what you carry.")
                LabeledContent("Carry weight for the haul") {
                    TextField("0", value: $carryKg, format: .number).multilineTextAlignment(.trailing).frame(width: 70)
                    Text("kg").foregroundStyle(Theme.A.muted)
                }
                .help("Most you carry without slowing down, on the mount you haul with: hover the weight bar in the game's inventory. Used for how many trips the bank takes. 0 = not set.")
            }
            .onChange(of: resource) { _, _ in Agent.shared.sendProfile() }
            .onChange(of: style) { _, _ in Agent.shared.sendProfile() }
            .onChange(of: home) { _, _ in Agent.shared.sendProfile() }
            .onChange(of: server) { _, _ in Agent.shared.sendProfile() }
            .onChange(of: risk) { _, _ in Agent.shared.sendProfile() }
            .onChange(of: premium) { _, _ in Agent.shared.sendProfile() }
            .onChange(of: walk) { _, _ in Agent.shared.sendProfile() }
            Section("Plan") {
                LabeledContent("Daily goal (units)") {
                    TextField("300", value: $dailyFiber, format: .number).multilineTextAlignment(.trailing).frame(width: 70)
                }
                LabeledContent("Bonus city days") {
                    HStack(spacing: 4) {
                        ForEach([(2, "Mon"), (3, "Tue"), (4, "Wed"), (5, "Thu"), (6, "Fri")], id: \.0) { d, name in
                            Toggle(name, isOn: Binding(
                                get: { lymhurstDays.split(separator: ",").contains(Substring(String(d))) },
                                set: { on in
                                    var s = Set(lymhurstDays.split(separator: ",").map(String.init))
                                    if on { s.insert(String(d)) } else { s.remove(String(d)) }
                                    lymhurstDays = s.sorted().joined(separator: ",")
                                }))
                            .toggleStyle(ChipToggleStyle()).controlSize(.small)
                        }
                    }
                }
                .help("Days you refine in the resource's bonus city (refine and haul styles). Focus fills its 30,000 cap in 3 days: keep them at most 3 days apart.")
                Picker("Highest tier to refine with focus", selection: $focusTier) {
                    Text("Automatic").tag(0)
                    ForEach(2...8, id: \.self) { Text("T\($0)").tag($0) }
                }
                LabeledContent("Spec focus reduction") {
                    TextField("0", value: $focusCut, format: .number.precision(.fractionLength(0...1)))
                        .multilineTextAlignment(.trailing).frame(width: 50)
                    Text("%").foregroundStyle(Theme.A.muted)
                }
                LabeledContent("Station fee") {
                    TextField("0", value: $stationPrice, format: .number).multilineTextAlignment(.trailing).frame(width: 70)
                    Text("silver / 100 nutrition").foregroundStyle(Theme.A.muted)
                }
                .help("Shown on the refining station's screen.")
            }
            .onChange(of: stationPrice) { _, _ in Agent.shared.sendStation() }
            .onChange(of: focusTier) { _, _ in Agent.shared.sendFocusTier() }
            .onChange(of: focusCut) { _, _ in Agent.shared.sendFocusCut() }
            Section("Automation") {
                Toggle("Start at login", isOn: $loginItem)
                    .onChange(of: loginItem) { _, _ in Automation.shared.applyLoginItem() }
                if let e = loginItemError { Text(e).font(.caption).foregroundStyle(Theme.A.bad) }
                Toggle("Open this window when Albion starts", isOn: $openWithAlbion)
                Toggle("Focus notifications (refining day, focus full)", isOn: $focusNote)
            }
            Section("About") {
                LabeledContent("Version", value: Updater.shared.current)
                Button("Check for updates") { Updater.shared.check() }
            }
            Section("Advanced") {
                LabeledContent("Teleport fee multiplier") {
                    TextField("1.156", value: $teleportG, format: .number.precision(.fractionLength(0...4)))
                        .multilineTextAlignment(.trailing).frame(width: 70)
                }
                LabeledContent("Premium, 30 days") {
                    TextField("3750", value: $premiumGold, format: .number).multilineTextAlignment(.trailing).frame(width: 70)
                    Text("gold").foregroundStyle(Theme.A.muted)
                }
                Toggle("Record the next dungeon or island visit", isOn: Binding(
                    get: { agent.view?.record_armed == true },
                    set: { agent.armRecording($0) }
                ))
                .help("For finding new game events. Files stay on this Mac and may hold nearby players' names. Stops on leaving; the Mists are never recorded.")
                Toggle("Record game traffic now", isOn: Binding(
                    get: { agent.view?.recording != nil },
                    set: { agent.setRecording($0) }
                ))
                .help("Stops by itself after 20 minutes.")
            }
            .onChange(of: teleportG) { _, _ in Agent.shared.sendTeleportG() }
            .onChange(of: premiumGold) { _, _ in Agent.shared.sendPremiumGold() }
        }
        .formStyle(.grouped)
        .scrollContentBackground(.hidden)
    }
}
