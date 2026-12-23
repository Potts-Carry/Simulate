import FlightDeckKit
import SwiftUI

/// Briefing items at a held spot. Warnings and cautions are always all shown.
struct PadMapHoldHazards: View {
    let controller: FlightDeckController
    let hazards: [BriefingAttentionItem]
    @State private var showsAll = false

    var body: some View {
        let serious = hazards.filter(\.severity.mustShowIndividually)
        let others = hazards.filter { !$0.severity.mustShowIndividually }
        let shown = showsAll || serious.isEmpty ? serious + others : serious
        PadSection("From the briefing") {
            ForEach(shown) { item in
                if item.id != shown.first?.id { PadDivider() }
                row(controller.briefingEntry(item.id) ?? PadBriefingEntry(item: item, route: nil, runways: nil))
            }
            if !serious.isEmpty, !others.isEmpty {
                PadDivider()
                PadActionRow(title: showsAll ? "Show fewer" : "Show \(others.count) more") {
                    withAnimation(.snappy) { showsAll.toggle() }
                }
            }
        }
    }

    private func row(_ entry: PadBriefingEntry) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            PadStatusLabel(status: entry.status, text: entry.headline).fontWeight(.semibold)
            ForEach([entry.item.altitudeLabel, entry.validity].compactMap { $0 }.filter { !$0.isEmpty }, id: \.self) {
                Text($0).font(.padDetail)
            }
            Text(entry.shortText).font(.padNote).foregroundStyle(.secondary).lineLimit(3)
        }
        .fixedSize(horizontal: false, vertical: true)
        .padRow()
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(entry.seriousness): \(entry.headline). \(entry.shortText)")
    }
}

/// Airspaces above a held spot. A tap outlines one on the map.
struct PadMapHoldAirspaces: View {
    let airspaces: [InspectedAirspace]
    let selectedId: String?
    let onSelect: (InspectedAirspace?) -> Void
    let onInspect: (InspectedAirspace) -> Void
    @State private var showsWide = false

    var body: some View {
        let local = airspaces.filter { !$0.isEnrouteBlanket }
        let wide = airspaces.filter(\.isEnrouteBlanket)
        PadSection("Airspace here") {
            rows(local)
            if !wide.isEmpty {
                if !local.isEmpty { PadDivider() }
                Button { withAnimation(.snappy) { showsWide.toggle() } } label: {
                    HStack(spacing: PadStyle.Space.medium) {
                        PadRowLabel(text: "En route airspace", detail: "Covers the whole region")
                        Spacer(minLength: 0)
                        Text("\(wide.count)").font(.padValue).foregroundStyle(.secondary)
                        PadDisclosure(isOpen: showsWide)
                    }
                    .padRow()
                    .accessibilityElement(children: .combine)
                }
                .buttonStyle(.plain)
                .accessibilityValue(showsWide ? "Expanded" : "Collapsed")
                if showsWide {
                    PadDivider()
                    rows(wide)
                }
            }
        }
    }

    private func rows(_ airspaces: [InspectedAirspace]) -> some View {
        ForEach(airspaces) { airspace in
            if airspace.id != airspaces.first?.id { PadDivider() }
            let isSelected = selectedId == airspace.id
            HStack(spacing: 0) {
                Button { onSelect(isSelected ? nil : airspace) } label: {
                    PadAirspaceRowLabel(airspace: airspace, selected: isSelected, showNote: true)
                        .padding(.vertical, PadStyle.Space.small)
                        .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(isSelected ? .isSelected : [])
                .accessibilityHint(isSelected ? "Removes the outline from the map" : "Outlines it on the map")
                PadMapCardButton(symbol: "info.circle", label: "Details of \(airspace.name)") { onInspect(airspace) }
            }
            .padding(.leading, PadStyle.Space.large)
            .padding(.trailing, PadStyle.Space.tight)
        }
    }
}
