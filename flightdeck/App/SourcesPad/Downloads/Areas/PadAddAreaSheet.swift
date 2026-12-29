import FlightDeckKit
import SwiftUI

/// Choosing an area to keep data for. The map shows where it reaches and the bar below what it costs.
struct PadAddAreaSheet: View {
    let controller: FlightDeckController
    let check: PadDownloadCheck

    @Environment(\.dismiss) private var dismiss
    @State private var path: [String] = []
    @State private var search = ""
    @State private var isSearching = false
    @State private var areas: [OfflineNamedArea] = []
    @State private var planned: OfflineArea?
    @State private var candidate: OfflineArea?
    @State private var drawn: [PadCoverageItem] = []
    @State private var focus: CoverageFocusRequest?

    private static let top = "map"
    private var store: AeroDataPackStore { controller.dataPackStore }

    var body: some View {
        NavigationStack(path: $path) {
            ScrollViewReader { list in
                List {
                    if isSearching {
                        results
                    } else {
                        map
                        suggestions
                        regions
                    }
                }
                // What was chosen further down shows on the map, which is above.
                .onChange(of: candidate) { withAnimation { list.scrollTo(Self.top, anchor: .top) } }
            }
            .padList()
            .navigationTitle("Add an area")
            .navigationBarTitleDisplayMode(.inline)
            .padFormBar()
            .searchable(
                text: $search, isPresented: $isSearching, placement: .navigationBarDrawer(displayMode: .always),
                prompt: "State or country"
            )
            .autocorrectionDisabled()
            .navigationDestination(for: String.self) { group in
                PadNamedAreaList(
                    title: group, areas: areas.filter { $0.group == group }, store: store, chosen: candidate?.id,
                    choose: choose
                )
            }
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if let candidate {
                PadAddAreaBar(store: store, area: candidate, isListLoading: check.isRunning) { dismiss() }
            }
        }
        .onAppear(perform: start)
        .onChange(of: candidate) { draw() }
        .padSheet()
    }

    private var map: some View {
        Section {
            PadCoverageMap(items: drawn, selectedIds: .constant(Set([candidate?.id].compactMap { $0 })), focusRequest: focus)
                .frame(height: 240)
                .id(Self.top)
                .listRowInsets(EdgeInsets())
                .listRowBackground(Color.padCard)
        }
    }

    private var suggestions: some View {
        Section {
            PadAreaChoiceRow(
                title: "Along the planned route",
                detail: planned.map { "\($0.title). 25 NM each side, 50 NM around the airports" } ?? "No route is planned",
                state: planned.map { state(of: $0) } ?? .unavailable
            ) { if let planned { choose(planned) } }
            PadAroundMeRow(controller: controller, state: state(of:), choose: choose)
        }
    }

    private var regions: some View {
        Section {
            ForEach(groups, id: \.name) { group in
                PadLinkRow(label: group.name, detail: group.detail) { path.append(group.name) }
                    .padListRow(padded: false)
            }
        } header: {
            PadListHeader(title: "By name")
        }
    }

    /// Headings in the order in which the areas come.
    private var groups: [(name: String, detail: String)] {
        areas.reduce(into: []) { groups, area in
            guard !groups.contains(where: { $0.name == area.group }) else { return }
            groups.append((area.group, area.states.isEmpty ? "By country" : "All, or by region or state"))
        }
    }

    @ViewBuilder
    private var results: some View {
        let found = OfflineNamedArea.matching(search)
        if found.isEmpty {
            PadPlaceholder(
                kind: .empty, title: "No area found", message: "Search for a state or a country, such as NJ or Germany."
            )
            .padListRow(padded: false)
        } else {
            Section {
                ForEach(found) { area in
                    PadAreaChoiceRow(
                        title: area.title, detail: area.title == area.group ? "All of it" : area.group,
                        state: state(of: area.area)
                    ) {
                        choose(area.area)
                    }
                }
            }
        }
    }

    private func state(of area: OfflineArea) -> PadAreaChoiceRow.State {
        .of(area, in: store, chosen: candidate?.id)
    }

    /// Shows `area` on the map, from wherever it was chosen.
    private func choose(_ area: OfflineArea) {
        candidate = area
        isSearching = false
        search = ""
        path = []
    }

    private func start() {
        guard areas.isEmpty else { return }
        areas = OfflineNamedArea.matching("")
        planned = controller.plannedFlightArea
        if let planned, state(of: planned) == .free { candidate = planned }
        draw()
    }

    private func draw() {
        let kept = store.subscriptions.offline.areas.filter { $0.id != candidate?.id }
        let chosen = candidate.map { PadCoverageItem($0, state: .available) }
        drawn = kept.map { PadCoverageItem($0, state: .installed) } + [chosen].compactMap { $0 }
        focus = CoverageFocusRequest(areas: chosen.map { [$0.area] } ?? drawn.map(\.area))
    }
}

extension OfflineNamedArea {
    /// The entry it makes in the pilot's list.
    var area: OfflineArea { OfflineArea(id: id, title: title, place: .named(id)) }
}

/// The surroundings of the present position. It follows the position without the rest of the sheet.
private struct PadAroundMeRow: View {
    let controller: FlightDeckController
    let state: (OfflineArea) -> PadAreaChoiceRow.State
    let choose: (OfflineArea) -> Void

    var body: some View {
        let here = controller.surroundingsArea
        PadAreaChoiceRow(
            title: here?.title ?? "Around me",
            detail: here == nil
                ? "No position. It needs a receiver or the location of this \(PadDevice.name)."
                : "\(Int(OfflineArea.surroundingsNm)) NM in every direction",
            state: here.map(state) ?? .unavailable
        ) { if let here { choose(here) } }
    }
}
