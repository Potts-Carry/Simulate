import FlightDeckKit
import SwiftUI

/// Downloads that run or wait: what they are for and how far they are, with a stop for each and for all.
struct PadDownloadProgressRows: View {
    let store: AeroDataPackStore

    @State private var isQueueOpen = false

    var body: some View {
        let activity = store.activity
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                PadRowLabel(text: headline(activity), detail: amount(activity)).monospacedDigit()
                Spacer(minLength: PadStyle.Space.medium)
                Button("Stop all", role: .destructive) { store.stopAllDownloads() }.buttonStyle(.bordered)
            }
            ProgressView(value: activity.overallFraction).accessibilityLabel("All downloads")
        }
        .padListRow()
        let entries = activity.currentTransfers + activity.queuedTransfers
        if entries.count > 1 {
            PadDisclosureRow(
                label: "\(entries.count) files", detail: isQueueOpen ? nil : preview(entries), isOpen: $isQueueOpen
            )
            .padListRow(padded: false)
            if isQueueOpen { ForEach(entries) { PadDownloadQueueRow(store: store, entry: $0) } }
        }
    }

    /// The area that all of it is for, or what it is.
    private func headline(_ activity: AeroDownloadActivity) -> String {
        let entries = activity.queueEntries
        let wanted = Set(entries.map(\.item))
        if let area = store.subscriptions.offline.areas.first(where: { store.items(of: $0).isSuperset(of: wanted) }) {
            return "Getting \(area.title)"
        }
        return entries.count == 1 ? "Getting \(PadDownloadWords.name(of: entries[0]))" : "Getting \(entries.count) files"
    }

    private func amount(_ activity: AeroDownloadActivity) -> String? {
        let done = activity.totalBatchBytes > 0
            ? "\(PadDownloadWords.size(activity.completedBatchBytes)) of \(PadDownloadWords.size(activity.totalBatchBytes))"
            : nil
        let room = store.freeSpace.map { "\(PadDownloadWords.room($0)) free" }
        let parts = [done, room].compactMap { $0 }
        return parts.isEmpty ? nil : parts.joined(separator: ". ") + "."
    }

    private func preview(_ entries: [AeroDownloadQueueEntry]) -> String {
        "\(PadDownloadWords.name(of: entries[0])), and \(entries.count - 1) more"
    }
}

/// One download that runs or waits.
struct PadDownloadQueueRow: View {
    let store: AeroDataPackStore
    let entry: AeroDownloadQueueEntry

    var body: some View {
        let name = PadDownloadWords.name(of: entry)
        PadControlRow(label: name, detail: detail) {
            PadDownloadControl(
                name: name, phase: entry.phase, isInstalled: false, download: {}, cancel: { store.stopDownload(entry) }
            )
        }
        .padListRow(padded: false)
    }

    private var detail: String? {
        let progress = PadDownloadStatus(entry.phase, bytes: entry.totalBytes)?.text
        return [progress, entry.editionLabel == nil ? nil : "next edition"].compactMap { $0 }.joined(separator: ", ")
    }
}

@MainActor
extension PadDownloadWords {
    /// Name of a download by itself. That of a chart sheet or a terrain region is only a place.
    static func name(of entry: AeroDownloadQueueEntry) -> String {
        switch entry.item {
        case .product(.faaNasrAirspace): "Airspace"
        case .product(.faaNasrWaypoints): "Airports, navaids and fixes"
        case .product(.faaAirportSurface): "Airport surfaces and taxiways"
        case .product(.faaCifp): PadDownloadProduct.procedures.title
        case .product(.faaDtpp): PadDownloadProduct.plates.title
        case .product(.faaVfrSectional): "Sectional charts of the whole US"
        case .product(.faaVfrTerminal): "Terminal area charts"
        case .product(.faaIfrLow): "IFR low altitude charts"
        case .product(.faaIfrHigh): "IFR high altitude charts"
        case .sheet(let key): sheetName(entry.title, key: key)
        case .areaTerrain: "Terrain of your areas"
        }
    }

    private static func sheetName(_ title: String, key: String) -> String {
        guard let set = ChartSet.all.first(where: { $0.ownsKey(key) }) else { return title }
        return "\(title), \(PadChartSetText.of(set).member)"
    }
}
