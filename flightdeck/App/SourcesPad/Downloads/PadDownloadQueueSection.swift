import FlightDeckKit
import SwiftUI

/// Downloads that run or wait, with a stop for each and for all.
struct PadDownloadQueueSection: View {
    let store: AeroDataPackStore

    @State private var isQueueOpen = false

    var body: some View {
        let activity = store.activity
        if activity.isBusy {
            Section {
                PadDownloadBatchProgress(activity: activity).padListRow()
                ForEach(activity.currentTransfers) { PadDownloadQueueRow(store: store, entry: $0) }
                let waiting = activity.queuedTransfers
                if !waiting.isEmpty {
                    PadDisclosureRow(
                        label: "\(waiting.count) waiting", detail: isQueueOpen ? nil : preview(waiting),
                        isOpen: $isQueueOpen
                    )
                    .padListRow(padded: false)
                    if isQueueOpen { ForEach(waiting) { PadDownloadQueueRow(store: store, entry: $0) } }
                }
            } header: {
                PadListHeader(title: "Downloading") {
                    Button("Stop all", role: .destructive) { store.stopAllDownloads() }
                }
            }
        }
    }

    private func preview(_ waiting: [AeroDownloadQueueEntry]) -> String {
        let names = waiting.prefix(2).map(PadDownloadWords.name).joined(separator: ", ")
        return waiting.count > 2 ? "\(names) and \(waiting.count - 2) more" : names
    }
}

/// How far all downloads together are.
struct PadDownloadBatchProgress: View {
    let activity: AeroDownloadActivity

    var body: some View {
        let items = max(activity.totalBatchItems, activity.queueEntries.count)
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            PadRowLabel(
                text: items > 0 ? "\(activity.completedBatchItems) of \(items) done" : "Starting",
                detail: activity.totalBatchBytes > 0
                    ? "\(PadDownloadWords.size(activity.completedBatchBytes)) of "
                        + "\(PadDownloadWords.size(activity.totalBatchBytes)), "
                        + "\(PadDownloadWords.size(activity.remainingBytes)) left"
                    : nil
            )
            .monospacedDigit()
            ProgressView(value: activity.overallFraction)
                .accessibilityLabel("All downloads")
        }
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
