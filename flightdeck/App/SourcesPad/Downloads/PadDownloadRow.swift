import FlightDeckKit
import SwiftUI

/// Row of a download: where it is, how it stands, and a control at the end.
struct PadDownloadRow<Control: View>: View {
    let title: String
    let status: PadDownloadStatus
    let coverage: [PadCoverageItem]
    let symbol: String
    @ViewBuilder let control: Control

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            PadCoverageThumbnail(items: coverage, symbol: symbol)
            PadRowLabel(text: title, detail: status.text, status: status.level)
                .monospacedDigit()
            Spacer(minLength: PadStyle.Space.small)
            control
        }
        .padRow()
    }
}

/// Product that is downloaded as a whole.
struct PadProductDownloadRow: View {
    let store: AeroDataPackStore
    let product: PadDownloadProduct

    var body: some View {
        PadDownloadRow(
            title: product.title, status: product.status(in: store), coverage: product.coverage(in: store),
            symbol: product.symbol
        ) {
            PadDownloadControl(
                name: product.title, phase: product.phase(in: store), isInstalled: product.isKept(in: store),
                download: download, cancel: { store.stopProductBundleDownload(product.authorities) }
            )
        }
        .padListRow(padded: false)
        .swipeActions(edge: .trailing) {
            if isHere { Button("Remove", role: .destructive, action: remove) }
        }
        .contextMenu {
            if isHere {
                Button("Remove", systemImage: "trash", role: .destructive, action: remove)
            } else {
                Button("Download", systemImage: "arrow.down.circle", action: download)
            }
        }
    }

    private var isHere: Bool { store.hasInstalledEdition(in: product.authorities) }

    private func download() { store.downloadProductBundle(product.authorities) }

    private func remove() { store.removeProductBundle(product.authorities) }
}

/// Set of sheets, volumes or regions that opens to choose from.
struct PadChartSetLinkRow: View {
    let store: AeroDataPackStore
    let set: ChartSet
    let onOpen: () -> Void

    var body: some View {
        let text = PadChartSetText.of(set)
        Button(action: onOpen) {
            PadDownloadRow(
                title: text.title, status: status(text), coverage: PadCoverageItem.members(of: set, in: store),
                symbol: text.symbol
            ) {
                if let phase { PadDownloadControl(name: text.title, phase: phase, isInstalled: false, download: {}, cancel: nil) }
                PadDisclosure()
            }
        }
        .buttonStyle(.plain)
        .padListRow(padded: false)
    }

    private var entries: [AeroDownloadQueueEntry] {
        store.activity.queueEntries.filter { entry in
            if case .sheet(let key) = entry.item { set.ownsKey(key) } else { false }
        }
    }

    private var phase: AeroDownloadPhase? {
        entries.first { $0.phase != .queued }?.phase
            ?? (entries.isEmpty && !store.isDownloading(in: set) ? nil : .queued)
    }

    private func status(_ text: PadChartSetText) -> PadDownloadStatus {
        let waiting = entries.filter { $0.phase == .queued }.count
        if let current = entries.first(where: { $0.phase != .queued }) {
            let progress = PadDownloadStatus(current.phase, bytes: current.totalBytes)?.text ?? ""
            return PadDownloadStatus(
                text: "\(current.title): \(progress)" + (waiting > 0 ? ". \(waiting) waiting" : "")
            )
        }
        if waiting > 0 { return PadDownloadStatus(text: "\(text.count(waiting)) waiting") }
        let listed = store.currentSheets(of: set)
        let installed = listed.filter(store.isSheetInstalled)
        if listed.isEmpty {
            return PadDownloadStatus(
                text: store.lastCatalogCheckUtc == nil ? "List not loaded yet" : "Not published yet"
            )
        }
        if installed.isEmpty { return PadDownloadStatus(text: "\(text.count(listed.count)) to choose from") }
        let size = PadDownloadWords.size(installed.reduce(Int64(0)) { $0 + $1.bytes })
        return PadDownloadStatus(text: "\(installed.count) of \(text.count(listed.count)) on this iPad, \(size)")
    }
}
