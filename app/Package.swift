// swift-tools-version:5.9
// Built by scripts/mac-app.sh, which also builds the Rust agent and puts it in the bundle.
import PackageDescription

let package = Package(
    name: "AlbionCompanion",
    platforms: [.macOS("15.0")],
    targets: [.executableTarget(name: "AlbionCompanion")]
)
