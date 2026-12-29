import FlightDeckKit
import Foundation

extension OfflineProduct {
    /// Name of its switch.
    var title: String {
        switch self {
        case .vfrCharts: "VFR charts"
        case .terminalCharts: "Terminal area charts"
        case .ifrCharts: "IFR charts"
        case .plates: "Plates and airport diagrams"
        case .terrain: "Terrain"
        }
    }

    /// Its name within a sentence.
    var noun: String {
        switch self {
        case .vfrCharts: "VFR charts"
        case .terminalCharts: "terminal area charts"
        case .ifrCharts: "IFR charts"
        case .plates: "plates"
        case .terrain: "terrain"
        }
    }
}

/// Writes how an area stands.
@MainActor
enum PadOfflineWords {
    /// The line below the name of an area. `terrain` is the size of what was cut out for it.
    static func line(for status: OfflineAreaStatus, of area: OfflineArea, terrain: Int64?) -> PadDownloadStatus {
        let end = area.untilS.map { ", until \(PadDownloadWords.day(Date(timeIntervalSince1970: $0)))" } ?? ""
        let gaps = missingProducts(status.unavailable, available: status.available).map { ". \($0)." } ?? ""
        switch status.state {
        case .ended: return PadDownloadStatus(text: "This flight is over")
        case .unknown: return PadDownloadStatus(text: "Not known yet. The list of files is not here.")
        case .running(let done, let total):
            return PadDownloadStatus(
                text: total > 0 ? "\(PadDownloadWords.size(done)) of \(PadDownloadWords.size(total))" : "Waiting"
            )
        case .failed(let reason): return PadDownloadStatus(text: PadDownloadWords.failure(reason), level: .caution)
        case .missing:
            let size = status.missingBytes > 0 ? "\(PadDownloadWords.size(status.missingBytes)) to download" : "Not complete"
            return PadDownloadStatus(text: size + end + gaps, level: .caution)
        case .complete:
            guard !status.available.isEmpty else {
                return PadDownloadStatus(text: status.unavailable.isEmpty ? "Nothing is switched on" : gapsAlone)
            }
            return PadDownloadStatus(text: PadDownloadWords.size(status.bytes + (terrain ?? 0)) + end + gaps)
        }
    }

    static let gapsAlone = "Nothing you switched on is published here"

    /// Names what nobody publishes in an area, or what alone is there when that is shorter.
    static func missingProducts(_ missing: [OfflineProduct], available: [OfflineProduct]) -> String? {
        guard !missing.isEmpty else { return nil }
        if missing.count > 2, !available.isEmpty, available.count < missing.count {
            return "Only \(list(available, joined: .and)) available"
        }
        let names = list(missing, joined: .and)
        return names.prefix(1).uppercased() + names.dropFirst() + " not available"
    }

    private static func list(
        _ products: [OfflineProduct], joined type: ListFormatStyle<StringStyle, [String]>.ListType
    ) -> String {
        OfflineProduct.allCases.filter(products.contains).map(\.noun).formatted(.list(type: type))
    }
}
