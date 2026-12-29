import FlightDeckKit
import SwiftUI

/// The official briefing in route order: departure, en route, destination, other.
///
/// Warnings and cautions are always listed one by one. Everything else is counted on one line per
/// place until it is opened. A tap on an item shows its text and takes the map to it.
struct PadBriefingPanel: View {
    @Environment(\.padLayoutContext) private var layoutContext
    let summary: BriefingSummary
    let filters: Set<BriefingItemFilter>
    let filterCounts: [BriefingItemFilter: Int]
    let selectedItemId: String?
    var itemStatusBadges: [String: BriefingItemBadgeModel] = [:]
    let onToggleFilter: (BriefingItemFilter) -> Void
    let onSoloFilter: (BriefingItemFilter) -> Void
    /// Group to scroll to and open. Set back to `nil` once done, so that it can be asked for again.
    @Binding var focusGroupId: String?
    let onSelect: (BriefingAttentionItem) -> Void
    /// Opens the official PDF, at an item when one is given. `nil` until the PDF is here.
    let onOpenPdf: ((BriefingAttentionItem?) -> Void)?
    let isPdfLoading: Bool
    let onClose: () -> Void
    var isPresentedInSheet = false
    var onRebrief: (() -> Void)?
    var onToggleMapOverlay: (() -> Void)?
    var isMapOverlayVisible = true
    var onStartTour: (() -> Void)?
    var onClearBriefing: (() -> Void)?

    @State private var openGroups: Set<String> = []
    @State private var openItem: String?
    @State private var asksToRemove = false

    var body: some View {
        let content = VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            header
            PadBriefingFilters(filters: filters, counts: filterCounts, onToggle: onToggleFilter, onSolo: onSoloFilter)
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: PadStyle.Space.section) {
                        ForEach(summary.groups) { group in section(group).id(group.id) }
                    }
                    .padding(.horizontal, PadStyle.Space.medium)
                    .padding(.bottom, PadStyle.Space.large)
                }
                .onAppear { scroll(proxy) }
                .onChange(of: focusGroupId) { _, _ in scroll(proxy) }
            }
        }
        .padding(.top, PadStyle.Space.medium)
        .alert("Remove this briefing?", isPresented: $asksToRemove) {
            Button("Remove", role: .destructive) { onClearBriefing?() }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("It also disappears from the map. Flight Service keeps the record.")
        }

        if isPresentedInSheet {
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .padCardStrip(strip) {
                    PadCloseButton(diameter: PadMetrics.mapButtonSize, action: onClose)
                    menu
                }
        } else {
            content
                .frame(width: Self.width(in: layoutContext))
                .frame(maxHeight: .infinity)
                .padFloatingPanel()
        }
    }

    /// Where its buttons stand on a card that comes from below.
    private var strip: PadSideColumn? { isPresentedInSheet ? layoutContext.cardStrip : nil }

    /// Beside the map.
    static func width(in layout: PadLayoutContext) -> CGFloat { min(400, max(280, layout.availableWidth - 28)) }

    private func scroll(_ proxy: ScrollViewProxy) {
        guard let id = focusGroupId else { return }
        openGroups.insert(id)
        withAnimation(.snappy) { proxy.scrollTo(id, anchor: .top) }
        focusGroupId = nil
    }

    private var header: some View {
        HStack(alignment: .top, spacing: PadStyle.Space.small) {
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                Text(summary.title.replacingOccurrences(of: "→", with: " → "))
                    .font(.padTitle)
                    .accessibilityAddTraits(.isHeader)
                PadBriefingCounts(summary: summary)
                if let fetched = summary.fetchedAt {
                    TimelineView(.everyMinute) { timeline in
                        Text("Flight Service briefing, received \(PadFormat.age(since: fetched, now: timeline.date))")
                            .font(.padNote)
                            .foregroundStyle(.secondary)
                    }
                }
                if let line = summary.closureLine {
                    Text(line).font(.padNote).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 0)
            if strip == nil {
                menu
                PadCloseButton(action: onClose)
            }
        }
        .padding(.leading, PadStyle.Space.large)
        .padding(.trailing, PadStyle.Space.small)
    }

    private var menu: some View {
        Menu {
            if let onOpenPdf {
                Button("Open the PDF", systemImage: "doc.richtext") { onOpenPdf(nil) }
            } else if isPdfLoading {
                Text("The PDF is still loading")
            }
            if let onRebrief { Button("Update the briefing", systemImage: "arrow.clockwise", action: onRebrief) }
            if let onToggleMapOverlay {
                Button(
                    isMapOverlayVisible ? "Hide on the map" : "Show on the map",
                    systemImage: isMapOverlayVisible ? "eye.slash" : "eye", action: onToggleMapOverlay
                )
            }
            if let onStartTour { Button("Fly through the items", systemImage: "play", action: onStartTour) }
            if onClearBriefing != nil {
                Divider()
                Button("Remove briefing", systemImage: "trash", role: .destructive) { asksToRemove = true }
            }
        } label: {
            Image(systemName: "ellipsis").padRoundButton(diameter: strip == nil ? 32 : PadMetrics.mapButtonSize)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Briefing actions")
    }

    private func section(_ group: BriefingSummary.Group) -> some View {
        let isOpen = openGroups.contains(group.id)
        let rows = isOpen ? group.attention + group.other : group.attention
        return PadSection(group.title) {
            ForEach(rows) { item in
                if item.id != rows.first?.id { PadDivider(inset: PadBriefingItemRow.textInset) }
                PadBriefingItemRow(
                    item: item, change: itemStatusBadges[item.id], isOpen: openItem == item.id,
                    isSelected: selectedItemId == item.id, onOpenPdf: onOpenPdf
                ) {
                    withAnimation(.snappy) { openItem = openItem == item.id ? nil : item.id }
                    onSelect(item)
                }
            }
            if !group.other.isEmpty {
                if !rows.isEmpty { PadDivider() }
                Button {
                    withAnimation(.snappy) { _ = isOpen ? openGroups.remove(group.id) : openGroups.insert(group.id).memberAfterInsert }
                } label: {
                    HStack(alignment: .firstTextBaseline) {
                        Text(isOpen ? "Show fewer" : group.otherBreakdown)
                            .font(.padDetail)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.leading)
                        Spacer(minLength: PadStyle.Space.small)
                        PadDisclosure(isOpen: isOpen)
                    }
                    .padRow()
                }
                .buttonStyle(.plain)
            }
        }
    }
}

/// How many warnings and cautions the briefing has, in words.
struct PadBriefingCounts: View {
    let summary: BriefingSummary

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            if summary.warningCount > 0 {
                PadStatusLabel(status: .stop, text: Self.count(summary.warningCount, "warning"))
            }
            if summary.cautionCount > 0 {
                PadStatusLabel(status: .caution, text: Self.count(summary.cautionCount, "caution"))
            }
            if summary.warningCount + summary.cautionCount == 0 {
                PadStatusLabel(status: .note, text: Self.count(summary.advisoryCount, "notice"))
            }
        }
        .lineLimit(1)
    }

    static func count(_ number: Int, _ word: String) -> String { "\(number) \(word)\(number == 1 ? "" : "s")" }
}

/// Chooses which kinds of items the list and the map show.
private struct PadBriefingFilters: View {
    let filters: Set<BriefingItemFilter>
    let counts: [BriefingItemFilter: Int]
    let onToggle: (BriefingItemFilter) -> Void
    let onSolo: (BriefingItemFilter) -> Void

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: PadStyle.Space.small) {
                ForEach(BriefingItemFilter.allCases) { filter in
                    let count = counts[filter] ?? 0
                    Toggle("\(filter.rawValue) \(count)", isOn: Binding {
                        filters.contains(filter)
                    } set: { _ in
                        onToggle(filter)
                    })
                    .toggleStyle(.button)
                    .buttonStyle(.bordered)
                    .buttonBorderShape(.capsule)
                    .font(.padDetail)
                    .disabled(count == 0)
                    .contextMenu { Button("Show only these") { onSolo(filter) } }
                    .accessibilityLabel("\(filter.rawValue), \(count)")
                    .accessibilityAction(named: "Show only these") { onSolo(filter) }
                }
            }
            .padding(.horizontal, PadStyle.Space.large)
        }
    }
}
