import FlightDeckKit
import SwiftUI
import UIKit

/// Members of a chart set, to choose from on a map or in a list. What is downloaded once is
/// replaced by each new edition as soon as it is published.
struct PadChartSetView: View {
    let store: AeroDataPackStore
    let set: ChartSet

    @State private var query = ""
    @State private var selectedIds: Set<String> = []
    @State private var mapFocusRequest: CoverageFocusRequest?
    @State private var isConfirmingRemoveAll = false
    @State private var check = PadDownloadCheck()

    private var text: PadChartSetText { .of(set) }

    var body: some View {
        let ids = store.listedSheetIds(in: set)
        let members = ids.map { PadChartSetMember(id: $0, set: set, store: store) }
        let canSelect = ids.count > 1
        List {
            if members.isEmpty {
                empty
            } else {
                PadChartSetSummarySection(store: store, set: set)
                map(canSelect: canSelect)
                let shown = query.isEmpty ? members : members.filter { $0.matches(query) }
                section("Downloading", shown.filter(\.isRunning), canSelect: canSelect)
                section("On this \(PadDevice.name)", shown.filter { $0.isKept && !$0.isRunning }, canSelect: canSelect)
                section("Not downloaded", shown.filter { !$0.isKept && !$0.isRunning }, canSelect: canSelect)
                if shown.isEmpty {
                    PadPlaceholder(
                        kind: .empty, title: "No \(text.singular) found",
                        message: "Search for its name or for a state, such as WA."
                    )
                    .padListRow(padded: false)
                }
            }
        }
        .padList()
        .navigationTitle(text.title)
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $query, prompt: "Search \(text.plural)")
        .toolbar {
            if store.currentSheets(of: set).contains(where: store.isSheetInstalled) {
                ToolbarItem(placement: .secondaryAction) {
                    Button("Remove all \(text.plural)…", systemImage: "trash", role: .destructive) {
                        isConfirmingRemoveAll = true
                    }
                }
            }
        }
        .refreshable { await check.run(store) }
        .task { if ids.isEmpty { await check.run(store) } }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if canSelect, !selectedIds.isEmpty {
                PadChartSetSelectionBar(
                    store: store, set: set, members: members.filter { selectedIds.contains($0.id) },
                    selectedIds: $selectedIds
                )
            }
        }
        .onChange(of: ids) { _, listed in selectedIds.formIntersection(listed) }
        .alert(
            "Remove all \(text.plural) from this \(PadDevice.name)?", isPresented: $isConfirmingRemoveAll
        ) {
            Button("Remove all", role: .destructive) { store.removeAllSheets(in: set) }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("They are no longer updated. You can download them again at any time.")
        }
    }

    @ViewBuilder
    private var empty: some View {
        Group {
            if check.isRunning {
                PadPlaceholder(kind: .loading, title: "Loading the list of \(text.plural)")
            } else if check.hasFailed {
                PadPlaceholder(
                    kind: .failed, title: "The list of \(text.plural) did not load",
                    message: "Check the connection and pull down to try again."
                )
            } else {
                PadPlaceholder(
                    kind: .empty, title: "No \(text.plural) published", message: "Pull down to look again."
                )
            }
        }
        .padListRow(padded: false)
    }

    @ViewBuilder
    private func map(canSelect: Bool) -> some View {
        let items = PadCoverageItem.members(of: set, in: store)
        if items.count == 1 || CoverageArea.distinguish(items.map(\.area)) {
            Section {
                PadCoverageMap(
                    items: items, selectedIds: canSelect ? $selectedIds : .constant([]), focusRequest: mapFocusRequest
                )
                .frame(height: 380)
                .listRowInsets(EdgeInsets())
                .listRowBackground(Color.padCard)
            } footer: {
                PadCoverageLegend(items: items, canSelect: canSelect)
            }
        }
    }

    @ViewBuilder
    private func section(_ title: String, _ members: [PadChartSetMember], canSelect: Bool) -> some View {
        if !members.isEmpty {
            Section {
                ForEach(members) { member in
                    PadChartSetMemberRow(
                        store: store, member: member, isSelected: canSelect ? selectedIds.contains(member.id) : nil,
                        onSelect: { toggle(member.id) },
                        onShowOnMap: { mapFocusRequest = CoverageFocusRequest(areas: [$0]) }
                    )
                }
            } header: {
                PadListHeader(title: title) {
                    if canSelect, members.count > 1 { selectButton(members.map(\.id)) }
                }
            }
        }
    }

    private func selectButton(_ ids: [String]) -> some View {
        let isAll = selectedIds.isSuperset(of: ids)
        let which = query.isEmpty ? "all \(ids.count)" : "the \(ids.count) found"
        return Button(isAll ? "Deselect \(which)" : "Select \(which)") {
            if isAll { selectedIds.subtract(ids) } else { selectedIds.formUnion(ids) }
        }
    }

    private func toggle(_ id: String) {
        // As on the map, where the tap has to be confirmed because the finger covers the area.
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        if selectedIds.remove(id) == nil { selectedIds.insert(id) }
    }
}
