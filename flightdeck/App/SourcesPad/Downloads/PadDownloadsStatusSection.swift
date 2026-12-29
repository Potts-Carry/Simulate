import FlightDeckKit
import SwiftUI

/// What is being downloaded, or whether everything the pilot keeps is current and the button that makes it so.
struct PadDownloadsStatusSection: View {
    let store: AeroDataPackStore
    let check: PadDownloadCheck

    var body: some View {
        Section {
            if store.activity.isBusy {
                PadDownloadProgressRows(store: store)
            } else {
                state(store.missingDownloads)
            }
            if let date = store.referenceUtcOverride {
                PadStatusLabel(
                    status: .caution,
                    text: "Validity is tested as if today were \(PadDownloadWords.day(date)). End it under Advanced."
                )
                .padListRow()
            }
        }
    }

    @ViewBuilder
    private func state(_ missing: Int) -> some View {
        PadControlRow(label: headline(missing), detail: storage) {
            if missing > 0 {
                Button("Update") { store.updateAllSubscriptions() }
                    .padButton(isFirst: true)
            } else {
                Button("Check now") {
                    Task {
                        await check.run(store)
                        store.updateAllSubscriptions()
                    }
                }
                .padButton(isFirst: false)
                .disabled(check.isRunning)
            }
        }
        .padListRow(padded: false)
        if store.isWaitingForWiFi, missing > 0 {
            PadStatusLabel(
                status: .note,
                text: "This comes by itself on Wi-Fi. “Update” gets it now, over this connection."
            )
            .padListRow()
        }
        TimelineView(.everyMinute) { timeline in checked(at: timeline.date) }
            .padListRow()
    }

    private func headline(_ missing: Int) -> String {
        switch missing {
        case 0 where !store.isAnythingWanted: "Nothing downloaded"
        case 0: "Everything is current"
        case 1: "1 download is missing"
        default: "\(missing) downloads are missing"
        }
    }

    private var storage: String {
        let bytes = store.downloadedBytes
        return bytes > 0 ? "\(PadDownloadWords.size(bytes)) on this \(PadDevice.name)" : "No space used yet"
    }

    private func checked(at now: Date) -> some View {
        let last = store.lastCatalogCheckUtc.map { PadFormat.age(since: $0, now: now) }
        return Group {
            if check.isRunning {
                HStack(spacing: PadStyle.Space.medium) {
                    PadSpinner()
                    Text("Looking for new editions").font(.padDetail).foregroundStyle(.secondary)
                }
            } else if check.hasFailed {
                PadStatusLabel(
                    status: .caution,
                    text: "Could not look for new editions. "
                        + (last.map { "The last answer came \($0)." } ?? "Check the connection.")
                )
            } else {
                PadStatusLabel(status: .note, text: last.map { "Looked for new editions \($0)" } ?? "Not checked yet")
            }
        }
    }
}
