// Draws the app icon (1024 px): dark wood tile, gold trim, parchment shield, a bronze leaf.
import AppKit

let S: CGFloat = 1024
let img = NSImage(size: NSSize(width: S, height: S))
img.lockFocus()
let ctx = NSGraphicsContext.current!.cgContext
func c(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1) -> CGColor { CGColor(red: r / 255, green: g / 255, blue: b / 255, alpha: a) }

// macOS icon grid: 824 px rounded square centred, radius ~185
let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
let tilePath = CGPath(roundedRect: tile, cornerWidth: 185, cornerHeight: 185, transform: nil)
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -12), blur: 28, color: c(0, 0, 0, 0.45))
ctx.addPath(tilePath); ctx.setFillColor(c(42, 32, 24)); ctx.fillPath()
ctx.restoreGState()
// wood gradient
ctx.saveGState(); ctx.addPath(tilePath); ctx.clip()
let wood = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: [c(78, 58, 40), c(38, 28, 20)] as CFArray, locations: [0, 1])!
ctx.drawLinearGradient(wood, start: CGPoint(x: 0, y: 924), end: CGPoint(x: 0, y: 100), options: [])
// faint grain
ctx.setStrokeColor(c(255, 230, 190, 0.05)); ctx.setLineWidth(3)
for i in stride(from: 120, to: 924, by: 38) {
    ctx.move(to: CGPoint(x: 100, y: CGFloat(i))); ctx.addCurve(to: CGPoint(x: 924, y: CGFloat(i) + 14), control1: CGPoint(x: 400, y: CGFloat(i) + 18), control2: CGPoint(x: 650, y: CGFloat(i) - 12))
}
ctx.strokePath()
ctx.restoreGState()
// gold trim
ctx.addPath(CGPath(roundedRect: tile.insetBy(dx: 22, dy: 22), cornerWidth: 165, cornerHeight: 165, transform: nil))
ctx.setStrokeColor(c(217, 179, 106)); ctx.setLineWidth(10); ctx.strokePath()

// shield
let shield = CGMutablePath()
shield.move(to: CGPoint(x: 512, y: 790))
shield.addCurve(to: CGPoint(x: 735, y: 715), control1: CGPoint(x: 600, y: 790), control2: CGPoint(x: 690, y: 765))
shield.addCurve(to: CGPoint(x: 512, y: 225), control1: CGPoint(x: 745, y: 470), control2: CGPoint(x: 640, y: 300))
shield.addCurve(to: CGPoint(x: 289, y: 715), control1: CGPoint(x: 384, y: 300), control2: CGPoint(x: 279, y: 470))
shield.addCurve(to: CGPoint(x: 512, y: 790), control1: CGPoint(x: 334, y: 765), control2: CGPoint(x: 424, y: 790))
shield.closeSubpath()
ctx.saveGState(); ctx.addPath(shield); ctx.clip()
let parch = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: [c(246, 236, 212), c(220, 199, 158)] as CFArray, locations: [0, 1])!
ctx.drawLinearGradient(parch, start: CGPoint(x: 512, y: 790), end: CGPoint(x: 512, y: 225), options: [])
ctx.restoreGState()
ctx.addPath(shield); ctx.setStrokeColor(c(217, 179, 106)); ctx.setLineWidth(16); ctx.strokePath()
ctx.addPath(shield); ctx.setStrokeColor(c(110, 74, 30)); ctx.setLineWidth(4); ctx.strokePath()

// leaf
let leaf = CGMutablePath()
leaf.move(to: CGPoint(x: 512, y: 300))
leaf.addCurve(to: CGPoint(x: 512, y: 700), control1: CGPoint(x: 360, y: 400), control2: CGPoint(x: 380, y: 620))
leaf.addCurve(to: CGPoint(x: 512, y: 300), control1: CGPoint(x: 644, y: 620), control2: CGPoint(x: 664, y: 400))
leaf.closeSubpath()
ctx.saveGState(); ctx.addPath(leaf); ctx.clip()
let green = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: [c(96, 140, 72), c(46, 92, 50)] as CFArray, locations: [0, 1])!
ctx.drawLinearGradient(green, start: CGPoint(x: 512, y: 700), end: CGPoint(x: 512, y: 300), options: [])
ctx.restoreGState()
ctx.addPath(leaf); ctx.setStrokeColor(c(60, 44, 22)); ctx.setLineWidth(8); ctx.strokePath()
// midrib + veins, kept inside the leaf
ctx.saveGState(); ctx.addPath(leaf); ctx.clip()
ctx.setStrokeColor(c(235, 220, 170, 0.9)); ctx.setLineWidth(9); ctx.setLineCap(.round)
ctx.move(to: CGPoint(x: 512, y: 270)); ctx.addLine(to: CGPoint(x: 512, y: 680)); ctx.strokePath()
ctx.setLineWidth(6)
for (y, dx) in [(380, 70), (460, 92), (540, 92), (615, 66)] as [(CGFloat, CGFloat)] {
    ctx.move(to: CGPoint(x: 512, y: y)); ctx.addLine(to: CGPoint(x: 512 - dx, y: y + 55))
    ctx.move(to: CGPoint(x: 512, y: y)); ctx.addLine(to: CGPoint(x: 512 + dx, y: y + 55))
}
ctx.strokePath()
ctx.restoreGState()
// stem
ctx.setStrokeColor(c(60, 44, 22)); ctx.setLineWidth(12)
ctx.move(to: CGPoint(x: 512, y: 300)); ctx.addLine(to: CGPoint(x: 512, y: 255)); ctx.strokePath()

img.unlockFocus()
let rep = NSBitmapImageRep(data: img.tiffRepresentation!)!
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
