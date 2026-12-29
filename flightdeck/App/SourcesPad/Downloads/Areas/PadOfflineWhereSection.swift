import FlightDeckKit
import SwiftUI

/// The pilot's areas, each with how it stands.
struct PadOfflineWhereSection: View {
    let store: AeroDataPackStore
    let onOpen: (OfflineArea) -> Void
    let onAdd: () -> Void

    @State private var leaving: OfflineArea?

    var body: some View {
        let choice = store.subscriptions.offline
        Section {
            ForEach(choice.areas) { area in
                PadOfflineAreaRow(store: store, area: area, onOpen: { onOpen(area) })
                    .padSwipeToRemove { leaving = area }
                    .contextMenu {
                        Button("Remove", systemImage: "trash", role: .destructive) { leaving = area }
                    }
            }
            PadActionRow(title: "Add an area", action: onAdd)
                .padListRow(padded: false)
        } header: {
            PadListHeader(title: "Where")
        } footer: {
            Text(note(choice)).font(.padNote)
        }
        .padAreaRemoval($leaving, from: store)
    }

    private func note(_ choice: OfflineChoice) -> String {
        if choice.areas.isEmpty { return "Everything switched on above is downloaded for the areas you add." }
        if choice.products.isEmpty { return "Switch on above what to keep for these areas." }
        return "New editions come by themselves on Wi-Fi."
    }
}

/// An area with its size, or how far its download is.
struct PadOfflineAreaRow: View {
    let store: AeroDataPackStore
    let area: OfflineArea
    /// Name to show, where that of the area is given already.
    var title: String?
    var onOpen: (() -> Void)?

    @State private var terrain: Int64?

    var body: some View {
        let status = store.status(of: area)
        let line = PadOfflineWords.line(for: status, of: area, terrain: terrain)
        HStack(spacing: PadStyle.Space.medium) {
            PadRowButton(action: onOpen) {
                PadRowLabel(text: title ?? area.title, detail: line.text, status: line.level)
                    .monospacedDigit()
                    .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
                    .contentShape(Rectangle())
            }
            if let control = PadOfflineAreaControl(store: store, area: area, status: status) { control }
        }
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.small)
        .padListRow(padded: false)
        .task(id: store.areaTerrainBytes) { terrain = await store.terrainBytes(of: area) }
    }
}

extension AeroDownloadPhase {
    /// What a download control shows for `state`; `nil` when nothing is under way.
    init?(_ state: OfflineAreaStatus.State?) {
        switch state {
        case .running(let done, let total): self = done > 0 ? .downloading(Double(done) / Double(total)) : .queued
        case .failed(let reason): self = .failed(reason)
        case .ended, .unknown, .missing, .complete, nil: return nil
        }
    }
}

/// Download, progress with a stop, or done.
struct PadOfflineAreaControl: View {
    let store: AeroDataPackStore
    let area: OfflineArea
    private let phase: AeroDownloadPhase?
    private let isComplete: Bool

    /// `nil` when there is nothing to say or do.
    init?(store: AeroDataPackStore, area: OfflineArea, status: OfflineAreaStatus) {
        self.store = store
        self.area = area
        isComplete = status.state == .complete
        switch status.state {
        case .ended, .unknown: return nil
        case .complete where status.available.isEmpty: return nil
        case .running, .failed, .missing, .complete: phase = AeroDownloadPhase(status.state)
        }
    }

    var body: some View {
        PadDownloadControl(
            name: area.title, phase: phase, isInstalled: isComplete, download: { store.fetchForAreas(area) },
            cancel: { store.stopFetching(for: area) }
        )
    }
}

extension View {
    /// Asks before `area` goes with its files.
    func padAreaRemoval(
        _ area: Binding<OfflineArea?>, from store: AeroDataPackStore, onRemoved: @escaping () -> Void = {}
    ) -> some View {
        alert(
            "Remove \(area.wrappedValue?.title ?? "")?",
            isPresented: Binding { area.wrappedValue != nil } set: { if !$0 { area.wrappedValue = nil } },
            presenting: area.wrappedValue
        ) { leaving in
            Button("Remove", role: .destructive) {
                var choice = store.subscriptions.offline
                choice.areas.removeAll { $0.id == leaving.id }
                store.keep(choice, isAsked: false)
                onRemoved()
            }
            Button("Cancel", role: .cancel) {}
        } message: { _ in
            Text("Its files are deleted. Those that another area needs, or that you chose one by one, stay.")
        }
    }
}
