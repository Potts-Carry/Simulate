import FlightDeckKit
import SwiftUI

/// How much of a set is here, and the download of the rest.
struct PadChartSetSummarySection: View {
    let store: AeroDataPackStore
    let set: ChartSet

    var body: some View {
        let text = PadChartSetText.of(set)
        let current = store.currentSheets(of: set)
        let missing = current.filter { !store.isSheetInstalled($0) }
        let isBusy = store.isDownloading(in: set)
        Section {
            PadControlRow(
                label: "\(current.count - missing.count) of \(text.count(current.count)) on this \(PadDevice.name)", detail: validity
            ) {
                if isBusy {
                    Button("Stop") { store.stopSheetDownloads(in: set) }
                        .buttonStyle(.bordered)
                } else if !missing.isEmpty {
                    Button(current.count == 1 ? "Download" : "Download all") { store.downloadAllSheets(in: set) }
                        .padButton(isFirst: true)
                }
            }
            .padListRow(padded: false)
            if isBusy { PadSharedQueueProgress(activity: store.activity).padListRow() }
        } footer: {
            if !isBusy, !missing.isEmpty {
                Text(
                    "\(text.count(missing.count)) to download, "
                        + "\(PadDownloadWords.size(missing.reduce(Int64(0)) { $0 + $1.bytes })). "
                        + "New editions then arrive by themselves."
                )
                .font(.padNote)
            }
        }
    }

    private var validity: String {
        guard let first = store.currentSheets(of: set).first else { return "The first edition is not in effect yet" }
        let end = "Valid until \(PadDownloadWords.day(first.effectiveUntilUtc))."
        guard let next = store.upcomingSheets(of: set).first else { return end }
        return "\(end) The edition of \(PadDownloadWords.day(next.effectiveFromUtc)) is published."
    }
}

/// The queue is shared, so it can also hold other products and members of other sets.
private struct PadSharedQueueProgress: View {
    let activity: AeroDownloadActivity

    var body: some View {
        let items = max(activity.totalBatchItems, activity.queueEntries.count)
        let current = activity.currentTransfers.first ?? activity.queuedTransfers.first
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            PadRowLabel(
                text: current.map(PadDownloadWords.name) ?? "Starting",
                detail: "\(activity.completedBatchItems) of \(items) downloads done, "
                    + "\(PadDownloadWords.size(activity.remainingBytes)) left"
            )
            .monospacedDigit()
            ProgressView(value: activity.overallFraction)
                .accessibilityLabel("All downloads")
        }
    }
}
