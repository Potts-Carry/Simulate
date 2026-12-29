import FlightDeckKit
import SwiftUI

/// One area to choose.
struct PadAreaChoiceRow: View {
    enum State {
        case free, chosen
        /// In the pilot's list already.
        case added
        case unavailable

        @MainActor
        static func of(_ area: OfflineArea, in store: AeroDataPackStore, chosen: String?) -> Self {
            // The same route with another alternate reaches elsewhere, so it can be added again.
            if store.subscriptions.offline.areas.contains(where: { $0.id == area.id && $0.place == area.place }) {
                return .added
            }
            return area.id == chosen ? .chosen : .free
        }
    }

    let title: String
    var detail: String?
    let state: State
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            HStack(spacing: PadStyle.Space.medium) {
                PadRowLabel(text: title, detail: detail)
                Spacer(minLength: PadStyle.Space.medium)
                switch state {
                case .chosen: Image(systemName: "checkmark").font(.padBody).foregroundStyle(PadTheme.accent)
                case .added: Text("Added").font(.padDetail).foregroundStyle(.secondary)
                case .free, .unavailable: EmptyView()
                }
            }
            .padRow()
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(state == .added || state == .unavailable)
        .accessibilityAddTraits(state == .chosen ? .isSelected : [])
        .padListRow(padded: false)
    }
}

/// The areas of one part of the world: all of it, its regions, then the smallest parts.
struct PadNamedAreaList: View {
    let title: String
    let areas: [OfflineNamedArea]
    let store: AeroDataPackStore
    let chosen: String?
    let choose: (OfflineArea) -> Void

    var body: some View {
        List {
            section(nil, areas.filter { $0.states.count == areas.first?.states.count && $0.states.count > 1 }, "All of it")
            section("Regions", areas.filter { $0.states.count > 1 && $0.states.count != areas.first?.states.count })
            section("States", areas.filter { $0.states.count == 1 })
            section(nil, areas.filter(\.states.isEmpty))
        }
        .padList()
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder
    private func section(_ header: String?, _ areas: [OfflineNamedArea], _ detail: String? = nil) -> some View {
        if !areas.isEmpty {
            Section {
                ForEach(areas) { named in
                    PadAreaChoiceRow(
                        title: named.title, detail: detail, state: .of(named.area, in: store, chosen: chosen),
                        choose: { choose(named.area) }
                    )
                }
            } header: {
                if let header { PadListHeader(title: header) }
            }
        }
    }
}
