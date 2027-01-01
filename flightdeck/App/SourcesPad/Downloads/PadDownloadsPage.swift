import FlightDeckKit
import Foundation

/// Pages opened from the downloads sheet.
enum PadDownloadsPage: Hashable {
    case area(String)
    case files
    case chartSet(ChartSet)
    case advanced

    /// `--downloads-page files|sectional|dtpp|terrain|advanced` opens a page directly, for screenshots and
    /// checks; `area` opens the choice of an area.
    static var launchPath: [PadDownloadsPage] {
        switch launchPage {
        case "files": [.files]
        case "sectional": [.files, .chartSet(.sectional)]
        case "dtpp": [.files, .chartSet(.dtppVolumes)]
        case "terrain": [.files, .chartSet(.terrainRegions)]
        case "advanced": [.advanced]
        default: []
        }
    }

    static var isAddingAreaAtLaunch: Bool { launchPage == "area" }

    private static var launchPage: String? {
        let args = ProcessInfo.processInfo.arguments
        guard let flag = args.firstIndex(of: "--downloads-page"), args.indices.contains(flag + 1) else { return nil }
        return args[flag + 1]
    }
}
