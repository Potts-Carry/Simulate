import FlightDeckKit
import SwiftUI

/// What can be done with the selected members, below the list.
struct PadChartSetSelectionBar: View {
    let store: AeroDataPackStore
    let set: ChartSet
    let members: [PadChartSetMember]
    @Binding var selectedIds: Set<String>

    @State private var isConfirmingRemove = false

    private var running: [PadChartSetMember] { members.filter(\.isRunning) }
    /// Those that can be removed one by one.
    private var own: [PadChartSetMember] { members.filter(\.isOwn) }
    private var missing: [PadChartSetMember] { members.filter { !$0.isRunning && !$0.isComplete } }

    var body: some View {
        VStack(spacing: 0) {
            PadDivider(inset: 0)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.medium) {
                    label
                    Spacer(minLength: PadStyle.Space.medium)
                    actions
                }
                VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                    label
                    HStack(spacing: PadStyle.Space.medium) { actions }
                }
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.medium)
        }
        .background { Rectangle().fill(Color.padCard).ignoresSafeArea() }
        .alert(
            "Remove \(PadChartSetText.of(set).count(own.count)) from this \(PadDevice.name)?", isPresented: $isConfirmingRemove
        ) {
            Button("Remove", role: .destructive, action: remove)
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("They are no longer updated. You can download them again at any time.")
        }
    }

    private var label: some View {
        PadRowLabel(text: "\(members.count) selected", detail: summary).monospacedDigit()
    }

    private var summary: String {
        if !missing.isEmpty {
            return "\(missing.count) to download, \(PadDownloadWords.size(missing.reduce(0) { $0 + $1.missingBytes }))"
        }
        return running.isEmpty ? "On this \(PadDevice.name)" : "\(running.count) downloading"
    }

    @ViewBuilder
    private var actions: some View {
        Group {
            Button("Clear") { selectedIds.removeAll() }
            if !running.isEmpty {
                Button("Stop \(running.count)") {
                    for member in running { store.stopSheetDownload(id: member.id, in: set) }
                }
            } else if !own.isEmpty {
                Button("Remove \(own.count)", role: .destructive) {
                    if own.count > 1 { isConfirmingRemove = true } else { remove() }
                }
            }
        }
        .buttonStyle(.bordered)
        if !missing.isEmpty {
            Button("Download \(missing.count)") {
                let ids = missing.map(\.id)
                store.downloadSheets(ids: ids, in: set)
                selectedIds.subtract(ids)
            }
            .buttonStyle(.borderedProminent)
        }
    }

    private func remove() {
        let ids = own.map(\.id)
        store.removeSheets(ids: ids, in: set)
        selectedIds.subtract(ids)
    }
}
