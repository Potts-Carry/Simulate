import FlightDeckKit
import SwiftUI

/// Name of an item or of a group, with how serious it is and where in the flight it matters.
struct PadBriefingHeadline: View {
    let status: PadStatus
    let title: String
    let detail: String?
    var font = Font.padSection

    @ScaledMetric(relativeTo: .subheadline) private var symbolWidth = PadPlanFindingRow.symbolWidth

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            Image(systemName: status.symbol)
                .font(font)
                .foregroundStyle(status.tint)
                .frame(minWidth: symbolWidth)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(font)
                if let detail { Text(detail).font(.padDetail).foregroundStyle(.secondary) }
            }
            .fixedSize(horizontal: false, vertical: true)
        }
        .multilineTextAlignment(.leading)
        .accessibilityElement(children: .combine)
    }
}

/// One fact behind its symbol, aligned with the headline above it.
struct PadBriefingFact: View {
    let symbol: String
    let text: String
    var note: String?
    var status: PadStatus?

    @ScaledMetric(relativeTo: .subheadline) private var symbolWidth = PadPlanFindingRow.symbolWidth

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
            Image(systemName: status?.symbol ?? symbol)
                .foregroundStyle(status?.tint ?? .secondary)
                .frame(minWidth: symbolWidth)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(text)
                if let note { Text(note).font(.padNote).foregroundStyle(.secondary) }
            }
            .fixedSize(horizontal: false, vertical: true)
        }
        .font(.padDetail)
        .multilineTextAlignment(.leading)
    }
}

/// When and where the flight meets an item, and how high it reaches.
struct PadBriefingItemFacts: View {
    let entry: PadBriefingEntry
    /// Also what the pilot can read off the map or work out from the other facts.
    var isComplete = false

    @ScaledMetric(relativeTo: .subheadline) private var symbolWidth = PadPlanFindingRow.symbolWidth

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            if let category = entry.weatherCategory {
                HStack(spacing: PadStyle.Space.medium) {
                    Image(systemName: "cloud")
                        .foregroundStyle(.secondary)
                        .frame(minWidth: symbolWidth)
                        .accessibilityHidden(true)
                    PadCategoryLabel(category: category)
                    if entry.item.category == .taf { Text("when you pass").foregroundStyle(.secondary) }
                }
                .font(.padDetail)
            }
            if let passing = entry.passing { PadBriefingFact(symbol: "clock", text: passing) }
            if let validity = entry.validity, isComplete || entry.passing == nil {
                PadBriefingFact(symbol: "calendar", text: validity)
            }
            if let place = entry.place { PadBriefingFact(symbol: "mappin.and.ellipse", text: place) }
            if let altitude = entry.item.altitudeLabel { PadBriefingFact(symbol: "arrow.up.and.down", text: altitude) }
            if let conflict = entry.altitudeConflict {
                PadBriefingFact(symbol: PadStatus.caution.symbol, text: conflict, status: .caution)
            }
            if let runways = entry.runwaysLeft, !isComplete { PadBriefingFact(symbol: "road.lanes", text: runways) }
        }
    }
}

/// Chooses one item of a group. The chosen one is also the one that stands out on the map.
struct PadBriefingItemPicker: View {
    let entries: [PadBriefingEntry]
    let selectedId: String?
    let onTap: (String) -> Void

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: PadStyle.Space.small) {
                    ForEach(entries) { entry in chip(entry).id(entry.id) }
                }
            }
            .contentMargins(.horizontal, PadStyle.Space.large, for: .scrollContent)
            .onAppear {
                guard let selectedId else { return }
                proxy.scrollTo(selectedId, anchor: .center)
            }
            .onChange(of: selectedId) { _, id in
                guard let id else { return }
                withAnimation(.snappy) { proxy.scrollTo(id, anchor: .center) }
            }
        }
    }

    private func chip(_ entry: PadBriefingEntry) -> some View {
        Toggle(isOn: Binding { entry.id == selectedId } set: { _ in onTap(entry.id) }) {
            HStack(spacing: PadStyle.Space.small) {
                if let category = entry.weatherCategory {
                    Circle().fill(category.tint).frame(width: 10, height: 10)
                }
                Text(entry.shortName).lineLimit(1)
            }
            .font(.padDetail)
            .frame(minHeight: PadStyle.target - 12)
        }
        .toggleStyle(.button)
        .buttonStyle(.bordered)
        .buttonBorderShape(.capsule)
        .fixedSize()
        .accessibilityLabel(entry.headline + (entry.reference.map { ", \($0)" } ?? ""))
    }
}
