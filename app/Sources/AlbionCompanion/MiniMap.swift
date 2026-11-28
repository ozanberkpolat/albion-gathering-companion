import SwiftUI
import AppKit

/// Own harvests of the current zone, drawn like the game's minimap: the zone rectangle rotated
/// by -45 degrees, y up (same geometry as AFM's map images, MapImageGeometry). Dot colour =
/// tier, size = amount, faded = an earlier session, ring = enchant; white ring = where you are.
/// Pinch, scroll or the +/- buttons zoom, drag pans, double-click resets. "Top tier" keeps only
/// each resource's highest tier.enchant gathered here (all sessions).
struct MiniMap: View {
    let map: GameView.MapData
    var height: CGFloat = 220
    /// Zone biome (swamp, forest, steppe, mountain, highland): tints the ground.
    var biome: String? = nil
    /// Zone id: cells you mark (chill / danger) are kept per zone.
    var zone: String? = nil
    @State private var marks: [Int: String] = [:]
    @State private var kind = "all"
    @AppStorage("mapTopOnly") private var topOnly = true
    @AppStorage("mapHeat") private var heat = true
    @State private var scale: CGFloat = 1
    @State private var wheel = WheelZoom()
    @State private var pinch: CGFloat = 1
    @State private var pinchBase: CGFloat?
    /// Where you stand, kept in state: the scroll-wheel closure is made once on appear and would
    /// otherwise zoom about where you stood then.
    @State private var meNow: [Double]?
    @State private var offset: CGSize = .zero
    @State private var drag: CGSize = .zero
    @State private var canvasSize: CGSize = .zero

    private var kinds: [String] { Array(Set(map.points.map(\.kind))).sorted() }

    private static func level(_ p: GameView.MapPoint) -> Int { p.tier * 10 + (p.enchant ?? 0) }

    /// In-game enchant colours (.1 green, .2 blue, .3 purple, .4 gold).
    /// In-game enchant colours (.1 green, .2 blue, .3 purple, .4 gold), as the game shows them.
    static func enchantColor(_ e: Int) -> Color {
        [Color.clear,
         Color(red: 0.36, green: 0.80, blue: 0.36),
         Color(red: 0.30, green: 0.62, blue: 1.0),
         Color(red: 0.72, green: 0.42, blue: 0.95),
         Color(red: 1.0, green: 0.82, blue: 0.25)][min(max(e, 0), 4)]
    }

    /// Highest tier.enchant per resource kind.
    private var top: [String: Int] {
        map.points.reduce(into: [:]) { m, p in m[p.kind] = max(m[p.kind] ?? 0, Self.level(p)) }
    }

    private var shown: [GameView.MapPoint] {
        let t = top
        // this session's harvests always show (they are what you are doing now); the tier filter
        // thins out the history only
        return map.points.filter { (kind == "all" || $0.kind == kind) && (!topOnly || $0.now || Self.level($0) == t[$0.kind]) }
    }

    private var zoom: CGFloat { min(max(scale * pinch, 1), 8) }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                SectionTitle(text: "Your harvests here")
                    .help("Click a square to mark it: once = chill (white), twice = danger (red), three times = clear. Best areas: the zone in an 8 x 8 grid, each cell shaded by what you harvested there over all sessions (nodes respawn in the same places). Colour = tier, or the enchant colour for enchanted resources (rim = tier), size = amount, faded = earlier sessions, white ring = you. Scroll or pinch to zoom, drag to pan, double-click to reset.")
                Spacer()
                Toggle("Best areas", isOn: $heat).toggleStyle(ChipToggleStyle()).controlSize(.mini)
                Toggle("Top tier", isOn: $topOnly).toggleStyle(ChipToggleStyle()).controlSize(.mini)
                if kinds.count > 1 {
                    Picker("Resource", selection: $kind) {
                        Text("All").tag("all")
                        ForEach(kinds, id: \.self) { Text(Theme.resource($0)).tag($0) }
                    }
                    .labelsHidden().controlSize(.mini).fixedSize()
                }
            }
            canvas
                .frame(height: height)
                .background(
                    RadialGradient(colors: [Color.black.opacity(0.15), Color.black.opacity(0.45)], center: .center, startRadius: 10, endRadius: height),
                    in: RoundedRectangle(cornerRadius: 12))
                .clipShape(RoundedRectangle(cornerRadius: 12))
                .overlay(RoundedRectangle(cornerRadius: 12).stroke(Theme.A.edge))
                .contentShape(Rectangle())
                .gesture(MagnifyGesture().onChanged { v in
                    if pinchBase == nil { pinchBase = scale }
                    zoomTo((pinchBase ?? 1) * v.magnification)
                }.onEnded { _ in pinchBase = nil })
                .simultaneousGesture(DragGesture().onChanged { drag = $0.translation }.onEnded { _ in
                    offset = CGSize(width: offset.width + drag.width, height: offset.height + drag.height); drag = .zero
                })
                .onTapGesture(count: 2) { reset() }
                .background(GeometryReader { g in Color.clear.onAppear { canvasSize = g.size }.onChange(of: g.size) { _, s in canvasSize = s } })
                .onTapGesture { p in if let c = cell(at: p) { cycle(c) } }
                // mouse wheel / two-finger scroll over the map zooms it (the page does not scroll then)
                .onHover { wheel.over = $0 }
                .onAppear {
                    wheel.start { dy in zoomTo(zoom * exp(dy * 0.08)) }
                }
                .onDisappear { wheel.stop() }
                .onAppear { marks = CellMarks.of(zone); meNow = map.me }
                // the wheel closure holds this view's copy: remake it when the map (zone, you) changes
                .onChange(of: map.me) { _, m in meNow = m; wheel.start { dy in zoomTo(zoom * exp(dy * 0.08)) } }
                .onChange(of: map.bounds) { _, _ in wheel.start { dy in zoomTo(zoom * exp(dy * 0.08)) } }
                .onChange(of: zone) { _, z in marks = CellMarks.of(z) }
                .overlay(alignment: .topTrailing) { zoomButtons }
                .accessibilityLabel("Mini map: \(shown.count) of your harvests in this zone")
            legend
        }
    }

    private var zoomButtons: some View {
        HStack(spacing: 2) {
            Button { zoomTo(zoom / 1.5) } label: { Image(systemName: "minus") }
                .help("Zoom out")
            Button { zoomTo(zoom * 1.5) } label: { Image(systemName: "plus") }
                .help("Zoom in")
            Button { reset() } label: { Image(systemName: "arrow.counterclockwise") }
                .help("Reset").disabled(zoom <= 1)
        }
        .buttonStyle(.borderless).controlSize(.small).foregroundStyle(.white)
        .padding(4).background(.black.opacity(0.45), in: RoundedRectangle(cornerRadius: 6))
        .padding(6)
    }

    /// Tier chips for what is on the map now.
    private var legend: some View {
        let tiers = Array(Set(shown.map(\.tier))).sorted()
        return HStack(spacing: 6) {
            ForEach(tiers, id: \.self) { t in
                HStack(spacing: 4) {
                    Circle().fill(Theme.tier(t)).frame(width: 8, height: 8)
                    Text("T\(t)").font(.system(size: 10, weight: .semibold)).foregroundStyle(Theme.A.muted)
                }
            }
            Spacer()
            HStack(spacing: 4) {
                Circle().stroke(Theme.A.ink, lineWidth: 2).frame(width: 9, height: 9)
                Text("you").font(.system(size: 10)).foregroundStyle(Theme.A.muted)
            }
        }
    }

    /// Ground colour of the biome (no game art: a flat tint with a light-to-dark fall).
    private var ground: (Color, Color) {
        switch biome {
        case "swamp": (Color(red: 0.22, green: 0.33, blue: 0.27), Color(red: 0.12, green: 0.19, blue: 0.16))
        case "forest": (Color(red: 0.20, green: 0.36, blue: 0.22), Color(red: 0.10, green: 0.20, blue: 0.12))
        case "steppe": (Color(red: 0.42, green: 0.37, blue: 0.23), Color(red: 0.24, green: 0.21, blue: 0.13))
        case "mountain": (Color(red: 0.33, green: 0.34, blue: 0.38), Color(red: 0.18, green: 0.19, blue: 0.22))
        case "highland": (Color(red: 0.32, green: 0.29, blue: 0.34), Color(red: 0.17, green: 0.15, blue: 0.19))
        default: (Color.white.opacity(0.12), Color.white.opacity(0.05))
        }
    }

    private func reset() { scale = 1; pinch = 1; offset = .zero; drag = .zero }

    /// Zoom about where you stand (you stay put on screen); the middle when you are not here.
    private func zoomTo(_ z: CGFloat) {
        let new = min(max(z, 1), 8), old = zoom
        if new == 1 { reset(); return }
        if let me = meNow, me.count == 2, canvasSize.width > 0 {
            let side = min(canvasSize.width, canvasSize.height)
            let f = fraction(me[0], me[1])
            let px = (canvasSize.width - side) / 2 + f.x * side, py = (canvasSize.height - side) / 2 + f.y * side
            offset.width += (px - canvasSize.width / 2) * (old - new)
            offset.height += (py - canvasSize.height / 2) * (old - new)
        }
        scale = new
    }

    private var canvas: some View {
        Canvas { ctx, size in
            let side = min(size.width, size.height)
            let origin = CGPoint(x: (size.width - side) / 2, y: (size.height - side) / 2)
            let mid = CGPoint(x: size.width / 2, y: size.height / 2)
            let z = zoom
            let shift = CGSize(width: offset.width + drag.width, height: offset.height + drag.height)
            func place(_ x: Double, _ y: Double) -> CGPoint {
                let f = fraction(x, y)
                let p = CGPoint(x: origin.x + f.x * side, y: origin.y + f.y * side)
                return CGPoint(x: mid.x + (p.x - mid.x) * z + shift.width, y: mid.y + (p.y - mid.y) * z + shift.height)
            }
            let b = map.bounds
            var outline = Path()
            outline.addLines([place(b[0], b[1]), place(b[2], b[1]), place(b[2], b[3]), place(b[0], b[3])])
            outline.closeSubpath()
            let (light, dark) = ground
            ctx.fill(outline, with: .linearGradient(Gradient(colors: [light, dark]), startPoint: place(b[0], b[3]), endPoint: place(b[2], b[1])))
            // a survey grid along the zone's own axes, clipped to the ground
            ctx.drawLayer { g in
                g.clip(to: outline)
                var grid = Path()
                for k in 1..<8 {
                    let f = Double(k) / 8
                    let x = b[0] + (b[2] - b[0]) * f, y = b[1] + (b[3] - b[1]) * f
                    grid.move(to: place(x, b[1])); grid.addLine(to: place(x, b[3]))
                    grid.move(to: place(b[0], y)); grid.addLine(to: place(b[2], y))
                }
                g.stroke(grid, with: .color(Color.white.opacity(0.06)), lineWidth: 0.6)
            }
            ctx.stroke(outline, with: .color(Color.black.opacity(0.35)), lineWidth: 4)
            ctx.stroke(outline, with: .color(Color.white.opacity(0.28)), lineWidth: 1)
            // dots grow a little with zoom so nearby spots separate without turning into blobs
            let grow = sqrt(z)
            // hot spots: nodes respawn where they were, so the places you harvested again and
            // again (all sessions) are where to go back to. Binned on a grid, weighted by amount
            // and tier, coloured by the best tier in the cell.
            if heat {
                // regions, not spots: the zone cut into an 8 x 8 grid on its own axes; each cell is
                // shaded by how much (amount x tier value) you harvested in it over all sessions,
                // in the colour of the best tier found there
                let n = 8
                let w = (b[2] - b[0]) / Double(n), h = (b[3] - b[1]) / Double(n)
                var cells = [Int: (w: Double, tier: Int, count: Int)]()
                for p in shown {
                    let cx = min(max(Int((p.x - b[0]) / w), 0), n - 1), cy = min(max(Int((p.y - b[1]) / h), 0), n - 1)
                    var e = cells[cy * n + cx] ?? (0, 0, 0)
                    e = (e.w + Double(p.amount) * pow(2, Double(p.tier - 3)), max(e.tier, p.tier), e.count + 1)
                    cells[cy * n + cx] = e
                }
                let top = cells.values.map(\.w).max() ?? 1
                for (k, e) in cells {
                    let x0 = b[0] + Double(k % n) * w, y0 = b[1] + Double(k / n) * h
                    var cell = Path()
                    cell.addLines([place(x0, y0), place(x0 + w, y0), place(x0 + w, y0 + h), place(x0, y0 + h)])
                    cell.closeSubpath()
                    let share = e.w / top
                    ctx.fill(cell, with: .color(Theme.tier(e.tier).opacity(0.12 + 0.5 * share)))
                    if z >= 1.5 {
                        let c = place(x0 + w / 2, y0 + h / 2)
                        ctx.draw(Text("\(e.count)").font(.system(size: 10, weight: .bold)).foregroundColor(.white.opacity(0.8)), at: c)
                    }
                }
            }
            // your marks on the grid: chill = white box, danger = red box
            let n = 8, cw = (b[2] - b[0]) / Double(n), chh = (b[3] - b[1]) / Double(n)
            for (k, m) in marks {
                let x0 = b[0] + Double(k % n) * cw, y0 = b[1] + Double(k / n) * chh
                var cell = Path()
                cell.addLines([place(x0, y0), place(x0 + cw, y0), place(x0 + cw, y0 + chh), place(x0, y0 + chh)])
                cell.closeSubpath()
                let col = m == "danger" ? Theme.A.bad : Color.white
                ctx.fill(cell, with: .color(col.opacity(0.14)))
                ctx.stroke(cell, with: .color(col), lineWidth: 2.5)
            }
            for p in shown {
                let c = place(p.x, p.y)
                let r = (2.5 + min(Double(p.amount), 12) / 3) * grow
                // like the game: an enchanted resource takes its enchant colour; the tier colour
                // stays as the rim. Plain resources are filled with the tier colour.
                let e = p.enchant ?? 0
                let col = e > 0 ? Self.enchantColor(e) : Theme.tier(p.tier)
                ctx.fill(Path(ellipseIn: CGRect(x: c.x - 2 * r, y: c.y - 2 * r, width: 4 * r, height: 4 * r)),
                         with: .radialGradient(Gradient(colors: [col.opacity(p.now ? 0.35 : 0.15), col.opacity(0)]), center: c, startRadius: 0, endRadius: 2 * r))
                let dot = Path(ellipseIn: CGRect(x: c.x - r, y: c.y - r, width: 2 * r, height: 2 * r))
                ctx.fill(dot, with: .color(col.opacity(p.now ? 0.95 : 0.45)))
                ctx.stroke(dot, with: .color(e > 0 ? Theme.tier(p.tier) : Color.black.opacity(0.45)), lineWidth: e > 0 ? 2 : 0.8)
            }
            if let me = map.me, me.count == 2 {
                let c = place(me[0], me[1])
                ctx.fill(Path(ellipseIn: CGRect(x: c.x - 11, y: c.y - 11, width: 22, height: 22)),
                         with: .radialGradient(Gradient(colors: [Color.white.opacity(0.35), Color.white.opacity(0)]), center: c, startRadius: 0, endRadius: 11))
                ctx.stroke(Path(ellipseIn: CGRect(x: c.x - 6, y: c.y - 6, width: 12, height: 12)), with: .color(.white), lineWidth: 2)
                ctx.fill(Path(ellipseIn: CGRect(x: c.x - 2, y: c.y - 2, width: 4, height: 4)), with: .color(.white))
            }
        }
    }

    /// The 8 x 8 cell under a click (the inverse of `place` in the canvas), nil outside the zone.
    private func cell(at q: CGPoint) -> Int? {
        let size = canvasSize
        guard size.width > 0 else { return nil }
        let side = min(size.width, size.height)
        let origin = CGPoint(x: (size.width - side) / 2, y: (size.height - side) / 2)
        let mid = CGPoint(x: size.width / 2, y: size.height / 2)
        let px = mid.x + (q.x - mid.x - offset.width - drag.width) / zoom
        let py = mid.y + (q.y - mid.y - offset.height - drag.height) / zoom
        let fx = (px - origin.x) / side, fy = (py - origin.y) / side
        let b = map.bounds
        let w = b[2] - b[0], h = b[3] - b[1]
        let a = -Double.pi / 4
        let canvasW = abs(w * cos(a)) + abs(h * sin(a)), canvasH = abs(w * sin(a)) + abs(h * cos(a))
        let rx = fx * canvasW - canvasW / 2, ry = canvasH / 2 - fy * canvasH
        let x = rx * cos(a) + ry * sin(a) + (b[0] + b[2]) / 2
        let y = -rx * sin(a) + ry * cos(a) + (b[1] + b[3]) / 2
        guard x >= b[0], x <= b[2], y >= b[1], y <= b[3] else { return nil }
        let n = 8
        return min(Int((y - b[1]) / (h / Double(n))), n - 1) * n + min(Int((x - b[0]) / (w / Double(n))), n - 1)
    }

    /// none -> chill -> danger -> none.
    private func cycle(_ c: Int) {
        guard let zone else { return }
        switch marks[c] {
        case nil: marks[c] = "chill"
        case "chill": marks[c] = "danger"
        default: marks[c] = nil
        }
        CellMarks.save(zone, marks)
    }

    /// Zone point -> 0..1 fraction of the rotated canvas (AFM MapImageGeometry.ToImageFraction).
    private func fraction(_ x: Double, _ y: Double) -> CGPoint {
        let b = map.bounds
        let w = b[2] - b[0], h = b[3] - b[1]
        let a = -Double.pi / 4
        let canvasW = abs(w * cos(a)) + abs(h * sin(a))
        let canvasH = abs(w * sin(a)) + abs(h * cos(a))
        let ox = x - (b[0] + b[2]) / 2, oy = y - (b[1] + b[3]) / 2
        let rx = ox * cos(a) - oy * sin(a)
        let ry = ox * sin(a) + oy * cos(a)
        return CGPoint(x: (rx + canvasW / 2) / canvasW, y: (canvasH / 2 - ry) / canvasH)
    }
}

/// Scroll-wheel zoom for the map: a local event monitor that takes scroll events while the
/// pointer is over the map (SwiftUI has no wheel gesture on macOS).
final class WheelZoom {
    var over = false
    private var monitor: Any?

    func start(_ zoom: @escaping (CGFloat) -> Void) {
        stop()
        monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self] e in
            guard let self, self.over else { return e }
            // a mouse wheel moves in whole lines, a trackpad in fine pixels
            let dy = e.hasPreciseScrollingDeltas ? e.scrollingDeltaY / 10 : e.scrollingDeltaY
            if dy != 0 { zoom(dy) }
            return nil
        }
    }

    func stop() {
        if let m = monitor { NSEvent.removeMonitor(m) }
        monitor = nil
    }
}

/// Squares you mark inside a zone (owner, 2026-11-28): chill = a quiet patch to gather in,
/// danger = mobs or players. Stored per zone id: {zone: {cell index: "chill" | "danger"}}.
enum CellMarks {
    static let key = "cellMarks"
    static func all() -> [String: [String: String]] {
        guard let d = UserDefaults.standard.data(forKey: key) else { return [:] }
        return (try? JSONDecoder().decode([String: [String: String]].self, from: d)) ?? [:]
    }
    static func of(_ zone: String?) -> [Int: String] {
        guard let zone, let m = all()[zone] else { return [:] }
        return Dictionary(uniqueKeysWithValues: m.compactMap { k, v in Int(k).map { ($0, v) } })
    }
    static func save(_ zone: String, _ marks: [Int: String]) {
        var a = all()
        a[zone] = marks.isEmpty ? nil : Dictionary(uniqueKeysWithValues: marks.map { (String($0.key), $0.value) })
        UserDefaults.standard.set(try? JSONEncoder().encode(a), forKey: key)
    }
}
