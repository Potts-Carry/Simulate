import FlightDeckKit
import Foundation

/// Pages opened from the downloads sheet.
enum PadDownloadsPage: Hashable {
    case chartSet(ChartSet)
    case advanced

    /// `--downloads-page sectional|dtpp|terrain|advanced` opens a page directly, for screenshots and checks.
    static var launchPath: [PadDownloadsPage] {
        let args = ProcessInfo.processInfo.arguments
        guard let flag = args.firstIndex(of: "--downloads-page"), args.indices.contains(flag + 1) else { return [] }
        switch args[flag + 1] {
        case "sectional": return [.chartSet(.sectional)]
        case "dtpp": return [.chartSet(.dtppVolumes)]
        case "terrain": return [.chartSet(.terrainRegions)]
        case "advanced": return [.advanced]
        default: return []
        }
    }
}
