import FlightDeckKit
import SwiftUI

extension NearbyNavigationCategory {
    var title: String {
        switch self {
        case .all: "All"
        case .airports: "Airports"
        case .navaids: "Navaids"
        case .waypoints: "Waypoints"
        }
    }
}

extension [NearbyNavigationCandidate] {
    func inCategory(_ category: NearbyNavigationCategory) -> Self {
        category == .all ? self : filter { $0.category == category }
    }
}

/// Chooses which kind of points near a spot to list.
struct PadNearbyFilter: View {
    let candidates: [NearbyNavigationCandidate]
    @Binding var category: NearbyNavigationCategory

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: PadStyle.Space.small) {
                ForEach(NearbyNavigationCategory.allCases) { choice in
                    let count = candidates.inCategory(choice).count
                    Toggle(isOn: Binding { category == choice } set: { _ in category = choice }) {
                        Text("\(choice.title) \(count)")
                            .font(.padDetail)
                            .frame(minHeight: PadStyle.target - PadStyle.Space.medium)
                    }
                    .disabled(count == 0 && choice != .all)
                    .accessibilityLabel("\(choice.title), \(count)")
                }
            }
            .toggleStyle(.button)
            .buttonStyle(.bordered)
            .buttonBorderShape(.capsule)
            .padding(.horizontal, PadStyle.Space.large)
        }
        .padding(.horizontal, -PadStyle.Space.large)
    }
}

/// A point near a spot: what it is, and how far away in which direction.
struct PadNearbyPointRow<Buttons: View>: View {
    let candidate: NearbyNavigationCandidate
    let hint: String
    let onTap: () -> Void
    @ViewBuilder let buttons: Buttons

    var body: some View {
        HStack(spacing: 0) {
            Button(action: onTap) {
                HStack(spacing: PadStyle.Space.medium) {
                    Image(systemName: candidate.point.pointSymbol)
                        .foregroundStyle(.secondary)
                        .frame(width: PadStyle.Space.section)
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        ViewThatFits(in: .horizontal) {
                            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.small) { name }.lineLimit(1)
                            VStack(alignment: .leading, spacing: 0) { name }
                        }
                        Text(detail).font(.padNote).foregroundStyle(.secondary).lineLimit(2)
                    }
                    Spacer(minLength: 0)
                }
                .font(.padBody)
                .multilineTextAlignment(.leading)
                .padding(.vertical, PadStyle.Space.small)
                .frame(minHeight: PadStyle.target)
                .contentShape(Rectangle())
                .accessibilityElement(children: .combine)
            }
            .buttonStyle(.plain)
            .accessibilityHint(hint)
            buttons
        }
        .padding(.leading, PadStyle.Space.large)
        .padding(.trailing, PadStyle.Space.tight)
    }

    @ViewBuilder
    private var name: some View {
        Text(candidate.point.identifier).fontWeight(.semibold)
        Text(PadPointWords.offset(candidate)).font(.padDetail).foregroundStyle(.secondary)
    }

    private var detail: String {
        let point = candidate.point
        let kind = if point.isUserWaypoint {
            "Your waypoint"
        } else if point.kind == .airport, !point.runways.isEmpty {
            // The list has both ends of each runway.
            point.runways.count <= 2 ? "1 runway" : "\((point.runways.count + 1) / 2) runways"
        } else {
            point.kind.routeTitle
        }
        return [kind, point.pointName].filter { !$0.isEmpty }.joined(separator: ", ")
    }
}

/// Where a spot is seen from the aircraft. Follows the aircraft, so it is a view of its own.
struct PadSpotFromAircraft: View {
    let controller: FlightDeckController
    let latitudeDeg: Double
    let longitudeDeg: Double

    var body: some View {
        if let way = PadWayFromAircraft(controller, latitudeDeg: latitudeDeg, longitudeDeg: longitudeDeg) {
            let speed = way.isSpeedPlanned ? " at \(String(format: "%.0f kt", way.speedKt))" : ""
            Text("\(PadPointWords.distance(way.distanceNm)) from here, \(way.bearing), \(way.time)\(speed)")
        } else {
            // Takes the room of the words above, so that nothing below moves when the position is lost.
            Text("888 NM from here, 888° magnetic, 88 min at 888 kt").hidden()
                .overlay(alignment: .topLeading) { Text("Distance not known without a position") }
        }
    }
}
