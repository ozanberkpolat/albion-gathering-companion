import SwiftUI

/// The world map and route planner (owner, 2026-11-28). Drawn by the app from the game's zone
/// positions and links (data/worldmap.tsv, data/links.tsv): no game art. Click a zone to route
/// to it from where you stand; safe = blue zones only, fast = fewest maps within your risk
/// setting. Both go around zones you marked as danger when another way exists.
struct WorldMap {
    struct Zone { let id: String; let name: String; let pos: CGPoint?; let safety: String; let city: Bool; var res: [(kind: String, tier: Int)] = [] }
    let zones: [String: Zone]
    let links: [String: [String]]
    let bounds: CGRect

    static let shared: WorldMap = {
        let dir = Bundle.main.resourceURL?.appendingPathComponent("data")
        func rows(_ f: String) -> [[String]] {
            guard let u = dir?.appendingPathComponent(f), let t = try? String(contentsOf: u, encoding: .utf8) else { return [] }
            return t.split(separator: "\n").filter { !$0.hasPrefix("#") }.map { $0.split(separator: "\t", omittingEmptySubsequences: false).map(String.init) }
        }
        var zones: [String: Zone] = [:]
        for r in rows("worldmap.tsv") where r.count >= 6 {
            let pos = Double(r[2]).flatMap { x in Double(r[3]).map { CGPoint(x: x, y: $0) } }
            zones[r[0]] = Zone(id: r[0], name: r[1], pos: pos, safety: r[4], city: r[5] == "1")
        }
        // resources per zone (zones.tsv: "fiber:4:200;hide:4:66"), for the map filter
        for r in rows("zones.tsv") where r.count >= 6 {
            zones[r[0]]?.res = r[5].split(separator: ";").compactMap { e in
                let f = e.split(separator: ":"); return f.count >= 2 ? (String(f[0]), Int(f[1]) ?? 0) : nil
            }
        }
        var links: [String: [String]] = [:]
        for r in rows("links.tsv") where r.count >= 2 { links[r[0]] = r[1].split(separator: ",").map(String.init) }
        let ps = zones.values.compactMap(\.pos)
        let b = CGRect(x: ps.map(\.x).min() ?? 0, y: ps.map(\.y).min() ?? 0, width: 1, height: 1)
        let bounds = CGRect(x: b.minX, y: b.minY, width: (ps.map(\.x).max() ?? 1) - b.minX, height: (ps.map(\.y).max() ?? 1) - b.minY)
        return WorldMap(zones: zones, links: links, bounds: bounds)
    }()

    static func rank(_ s: String) -> Int? { ["blue", "yellow", "red"].firstIndex(of: s) }

    /// Shortest walk from `a` to `b` through zones no riskier than `max`, around `avoid` when it can.
    func route(_ a: String, _ b: String, max: String, avoid: Set<String>) -> [String]? {
        bfs(a, { $0 == b }, max: max, avoid: avoid.subtracting([a, b])) ?? (avoid.isEmpty ? nil : bfs(a, { $0 == b }, max: max, avoid: []))
    }

    /// The closest zone (in map changes) that passes `goal`, with the walk there.
    func nearest(_ a: String, max: String, avoid: Set<String>, _ goal: @escaping (String) -> Bool) -> [String]? {
        let g = { (z: String) in z != a && goal(z) }
        return bfs(a, g, max: max, avoid: avoid.subtracting([a])) ?? (avoid.isEmpty ? nil : bfs(a, g, max: max, avoid: []))
    }

    private func bfs(_ a: String, _ goal: (String) -> Bool, max: String, avoid: Set<String>) -> [String]? {
        let limit = Self.rank(max) ?? 0
        func ok(_ id: String) -> Bool {
            guard !avoid.contains(id), let z = zones[id] else { return false }
            return z.city || (Self.rank(z.safety).map { $0 <= limit } ?? false)
        }
        var prev: [String: String] = [a: ""]
        var queue = [a], i = 0
        while i < queue.count {
            let z = queue[i]; i += 1
            if goal(z) {
                var path = [z]
                while let p = prev[path.last!], !p.isEmpty { path.append(p) }
                return path.reversed()
            }
            for n in links[z] ?? [] where prev[n] == nil && ok(n) {
                prev[n] = z
                queue.append(n)
            }
        }
        return nil
    }
}

struct WorldMapPane: View {
    let view: GameView
    @AppStorage("routePref") private var pref = "safe"
    @AppStorage("routeTo") private var dest = ""
    @AppStorage("mapKind") private var kind = ""
    @AppStorage("mapTier") private var tier = 0
    @State private var hover: String?
    @State private var scale: CGFloat = 1
    @State private var pinch: CGFloat = 1
    @State private var pinchBase: CGFloat?
    @State private var mapSize: CGSize = .zero
    /// Your zone, kept in state for the scroll-wheel closure (made once on appear).
    @State private var fromNow = ""
    @State private var offset: CGSize = .zero
    @State private var drag: CGSize = .zero
    @State private var wheel = WheelZoom()
    private let map = WorldMap.shared

    private var zoom: CGFloat { min(max(scale * pinch, 1), 12) }

    /// Where you stand, or your home city before the game says.
    private var from: String {
        if let z = view.zone?.id, map.zones[z] != nil { return z }
        return map.zones.values.first { $0.name == Profile.current.home }?.id ?? "0000"
    }

    /// The map filter: zones with that resource (at that tier, or any).
    private func matches(_ z: WorldMap.Zone) -> Bool {
        !kind.isEmpty && z.res.contains { $0.kind == kind && (tier == 0 || $0.tier == tier) }
    }

    private var maxRisk: String { pref == "safe" ? "blue" : Profile.current.risk }

    private var route: [String]? {
        guard !dest.isEmpty, dest != from else { return nil }
        return map.route(from, dest, max: maxRisk, avoid: Set(ZoneMark.danger.all.keys))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                SectionTitle(text: "Route planner")
                    .help("Click a zone to route there from where you are. Safe: blue zones only. Fast: fewest maps within your risk setting (Settings › Profile). Zones you marked as danger are avoided when another way exists. Scroll to zoom, drag to pan, double-click to reset.")
                Picker("Route", selection: $pref) { Text("Safe").tag("safe"); Text("Fast").tag("fast") }
                    .pickerStyle(.segmented).labelsHidden().frame(width: 160)
                Spacer()
                if !dest.isEmpty { Button("Clear") { dest = "" }.controlSize(.small) }
                Link("Albion Free Market planner", destination: URL(string: "https://albionfreemarket.com/albion-map")!).font(.caption)
            }
            filterBar
            summary
            GeometryReader { geo in
                canvas(geo.size)
                    .contentShape(Rectangle())
                    .gesture(MagnifyGesture().onChanged { v in
                        if pinchBase == nil { pinchBase = scale }
                        zoomTo((pinchBase ?? 1) * v.magnification)
                    }.onEnded { _ in pinchBase = nil })
                    .onAppear { mapSize = geo.size; fromNow = from }
                    .onChange(of: from) { _, f in fromNow = f; wheel.start { dy in zoomTo(zoom * exp(dy * 0.08)) } }
                    .onChange(of: geo.size) { _, s in mapSize = s }
                    .simultaneousGesture(DragGesture(minimumDistance: 4).onChanged { drag = $0.translation }.onEnded { _ in
                        offset = CGSize(width: offset.width + drag.width, height: offset.height + drag.height); drag = .zero
                    })
                    .onTapGesture(count: 2) { scale = 1; offset = .zero }
                    .onTapGesture { p in if let z = hit(p, geo.size), z != from { dest = z } }
                    .onContinuousHover { phase in
                        if case .active(let p) = phase { hover = hit(p, geo.size) } else { hover = nil }
                    }
                    .onHover { wheel.over = $0 }
                    .overlay(alignment: .topLeading) {
                        if let h = hover, let z = map.zones[h] {
                            Text("\(z.name) · \(z.city ? "town" : Theme.safety(z.safety).name)")
                                .font(.caption.weight(.semibold)).padding(.horizontal, 8).padding(.vertical, 4)
                                .background(.black.opacity(0.6), in: RoundedRectangle(cornerRadius: 6)).foregroundStyle(.white).padding(8)
                        }
                    }
            }
            .frame(minHeight: 360, maxHeight: .infinity)
            .background(Color(red: 0.30, green: 0.36, blue: 0.38), in: RoundedRectangle(cornerRadius: 12))
            .clipShape(RoundedRectangle(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).stroke(Theme.A.edge))
            .onAppear { wheel.start { dy in zoomTo(zoom * exp(dy * 0.08)) } }
            .onDisappear { wheel.stop() }
            if let r = route { steps(r) }
        }
    }

    /// Zoom about where you stand (your zone stays put on screen), not the middle of the map.
    private func zoomTo(_ z: CGFloat) {
        let new = min(max(z, 1), 12), old = zoom
        if new == 1 { scale = 1; offset = .zero; return }
        if let p = map.zones[fromNow.isEmpty ? from : fromNow]?.pos, mapSize.width > 0 {
            let b = map.bounds
            let fit = min(mapSize.width / b.width, mapSize.height / b.height) * 0.94
            offset.width += (p.x - b.midX) * fit * (old - new)
            offset.height += (b.midY - p.y) * fit * (old - new)
        }
        scale = new
    }

    // MARK: drawing

    /// World -> view: fit the world, y up, then zoom about the centre and pan.
    private func project(_ p: CGPoint, _ size: CGSize) -> CGPoint {
        let b = map.bounds
        let fit = min(size.width / b.width, size.height / b.height) * 0.94
        let x = (p.x - b.midX) * fit * zoom + size.width / 2 + offset.width + drag.width
        let y = (b.midY - p.y) * fit * zoom + size.height / 2 + offset.height + drag.height
        return CGPoint(x: x, y: y)
    }

    private func radius(_ size: CGSize) -> CGFloat {
        min(size.width / map.bounds.width, size.height / map.bounds.height) * 0.94 * zoom * 7.5
    }

    private func color(_ z: WorldMap.Zone) -> Color {
        z.city ? Theme.A.gold : Theme.safety(z.safety).color
    }

    private func canvas(_ size: CGSize) -> some View {
        let r = radius(size)
        let path = route ?? []
        let onRoute = Set(path)
        let marked = ZoneMark.danger.all, chill = ZoneMark.chill.all
        return Canvas { ctx, _ in
            // links, faint
            var lines = Path()
            for (a, ns) in map.links {
                guard let pa = map.zones[a]?.pos else { continue }
                for n in ns where n > a {
                    if let pb = map.zones[n]?.pos { lines.move(to: project(pa, size)); lines.addLine(to: project(pb, size)) }
                }
            }
            ctx.stroke(lines, with: .color(.white.opacity(0.08)), lineWidth: 1)
            // zone tiles (diamonds), towns gold
            for z in map.zones.values {
                guard let p = z.pos else { continue }
                let c = project(p, size)
                guard c.x > -r, c.y > -r, c.x < size.width + r, c.y < size.height + r else { continue }
                let rr = z.city ? r * 0.8 : r
                var d = Path()
                d.move(to: CGPoint(x: c.x, y: c.y - rr)); d.addLine(to: CGPoint(x: c.x + rr, y: c.y))
                d.addLine(to: CGPoint(x: c.x, y: c.y + rr)); d.addLine(to: CGPoint(x: c.x - rr, y: c.y)); d.closeSubpath()
                let hit = matches(z)
                let dim = (!path.isEmpty && !onRoute.contains(z.id)) || (!kind.isEmpty && !hit && !z.city)
                ctx.fill(d, with: .color(color(z).opacity(dim ? 0.3 : 0.9)))
                if hit { ctx.stroke(d, with: .color(Theme.A.gold), lineWidth: 3) }
                if marked[z.id] != nil { ctx.stroke(d, with: .color(Theme.A.bad), lineWidth: 2.5) }
                if chill[z.id] != nil { ctx.stroke(d, with: .color(.white), lineWidth: 2.5) }
                if z.id == hover { ctx.stroke(d, with: .color(.white.opacity(0.9)), lineWidth: 1.5) }
                if zoom >= 3 || z.city {
                    ctx.draw(Text(z.name).font(.system(size: z.city ? 11 : 9, weight: z.city ? .bold : .regular)).foregroundStyle(.white),
                             at: CGPoint(x: c.x, y: c.y + rr + 7))
                }
            }
            // the route: positioned stops only (halls have no place on the map)
            let pts = path.compactMap { map.zones[$0]?.pos }.map { project($0, size) }
            if pts.count > 1 {
                var line = Path()
                line.addLines(pts)
                ctx.stroke(line, with: .color(.black.opacity(0.5)), style: StrokeStyle(lineWidth: 7, lineCap: .round, lineJoin: .round))
                ctx.stroke(line, with: .color(.white), style: StrokeStyle(lineWidth: 3.5, lineCap: .round, lineJoin: .round))
            }
            // you and the destination
            if let p = map.zones[from]?.pos {
                let c = project(p, size)
                ctx.stroke(Path(ellipseIn: CGRect(x: c.x - 9, y: c.y - 9, width: 18, height: 18)), with: .color(.white), lineWidth: 3)
            }
            if let p = map.zones[dest]?.pos {
                let c = project(p, size)
                ctx.fill(Path(ellipseIn: CGRect(x: c.x - 7, y: c.y - 7, width: 14, height: 14)), with: .color(Theme.A.bad))
                ctx.stroke(Path(ellipseIn: CGRect(x: c.x - 7, y: c.y - 7, width: 14, height: 14)), with: .color(.white), lineWidth: 2)
            }
        }
    }

    /// The zone under the pointer.
    private func hit(_ p: CGPoint, _ size: CGSize) -> String? {
        let r = radius(size)
        var best: (String, CGFloat)?
        for z in map.zones.values {
            guard let pos = z.pos else { continue }
            let c = project(pos, size)
            let d = abs(c.x - p.x) + abs(c.y - p.y) // diamond distance
            if d <= r, d < (best?.1 ?? .infinity) { best = (z.id, d) }
        }
        return best?.0
    }

    // MARK: filter

    private var filterBar: some View {
        let found = map.zones.values.filter(matches).count
        return HStack(spacing: 10) {
            Picker("Resource", selection: $kind) {
                Text("All zones").tag("")
                ForEach(["fiber", "wood", "hide", "ore", "rock"], id: \.self) { Text(Theme.resource($0)).tag($0) }
            }
            .frame(width: 150)
            Picker("Tier", selection: $tier) {
                Text("Any tier").tag(0)
                ForEach(2...8, id: \.self) { Text("T\($0)").tag($0) }
            }
            .frame(width: 110).disabled(kind.isEmpty)
            if !kind.isEmpty {
                Text("\(found) zones").font(.subheadline).foregroundStyle(Theme.A.gold)
                Button("Route to the nearest") {
                    if let r = map.nearest(from, max: maxRisk, avoid: Set(ZoneMark.danger.all.keys), { map.zones[$0].map(matches) ?? false }) { dest = r.last ?? "" }
                }
                .controlSize(.small).disabled(found == 0)
                .help("The closest of these zones you can reach with the Safe / Fast setting.")
            }
        }
        .labelsHidden()
    }

    // MARK: route text

    @ViewBuilder private var summary: some View {
        let here = map.zones[from]?.name ?? "?"
        if dest.isEmpty {
            Text("From \(here): click a zone on the map.").foregroundStyle(Theme.A.muted)
        } else if let r = route {
            let open = r.compactMap { map.zones[$0] }.filter { !$0.city }
            let y = open.filter { $0.safety == "yellow" }.count, red = open.filter { $0.safety == "red" }.count
            let danger = r.filter { ZoneMark.danger.all[$0] != nil }.count
            HStack(spacing: 10) {
                Text("\(here) → \(map.zones[dest]?.name ?? "?")").font(.headline)
                Text("\(r.count - 1) maps").font(.headline).foregroundStyle(Theme.A.gold)
                Text(y + red == 0 ? "all blue" : [y > 0 ? "\(y) yellow" : nil, red > 0 ? "\(red) red (full loot)" : nil].compactMap { $0 }.joined(separator: ", "))
                    .font(.subheadline).foregroundStyle(red > 0 ? Theme.A.bad : y > 0 ? Theme.safety("yellow").color : Theme.safety("blue").color)
                if danger > 0 { Text("passes \(danger) of your danger zones (no other way)").font(.caption).foregroundStyle(Theme.A.bad) }
            }
        } else {
            Text(pref == "safe" ? "No all-blue way from \(here) to \(map.zones[dest]?.name ?? "?"). Try Fast." : "No way there within your risk setting (Settings › Profile).")
                .foregroundStyle(Theme.A.bad)
        }
    }

    private func steps(_ r: [String]) -> some View {
        let stops = r.compactMap { map.zones[$0] }.filter { $0.pos != nil }
        return VStack(alignment: .leading, spacing: 6) {
            SectionTitle(text: "Step by step")
            FlowLayout(spacing: 6) {
                ForEach(Array(stops.enumerated()), id: \.offset) { i, z in
                HStack(spacing: 4) {
                    Text("\(i)").font(.caption2.bold()).foregroundStyle(Theme.A.muted)
                    Text(z.name).font(.subheadline)
                }
                .padding(.horizontal, 8).padding(.vertical, 4)
                .overlay(Capsule().stroke(color(z), lineWidth: 1.5))
                }
            }
        }
    }
}

/// Wrapping row of chips.
struct FlowLayout: Layout {
    var spacing: CGFloat
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, line: CGFloat = 0
        for s in subviews {
            let z = s.sizeThatFits(.unspecified)
            if x + z.width > w, x > 0 { x = 0; y += line + spacing; line = 0 }
            x += z.width + spacing; line = max(line, z.height)
        }
        return CGSize(width: w == .infinity ? x : w, height: y + line)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, line: CGFloat = 0
        for s in subviews {
            let z = s.sizeThatFits(.unspecified)
            if x + z.width > bounds.maxX, x > bounds.minX { x = bounds.minX; y += line + spacing; line = 0 }
            s.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(z))
            x += z.width + spacing; line = max(line, z.height)
        }
    }
}
