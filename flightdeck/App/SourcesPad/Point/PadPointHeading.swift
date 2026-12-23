import FlightDeckKit
import SwiftUI

/// What the point is, and how far it is from the aircraft.
struct PadPointHeading: View {
    let controller: FlightDeckController
    let point: NavigationPoint
    let airport: ResolvedAirport?

    var body: some View {
        PadSection {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                Image(systemName: point.pointSymbol)
                    .font(.title3)
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(point.pointName.isEmpty ? point.identifier : point.pointName).font(.padTitle)
                    Text(kind).font(.padDetail).foregroundStyle(.secondary)
                }
                .fixedSize(horizontal: false, vertical: true)
            }
            .padRow()
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
            PadPointMetrics(controller: controller, point: point, elevation: elevation, longestRunway: longestRunway)
        }
    }

    private var kind: String {
        if point.isUserWaypoint { return "Your waypoint" }
        guard let airport else { return point.kind.routeTitle }
        return airport.towered ? "Airport with a control tower" : "Airport without a control tower"
    }

    /// Zero stands for an unknown elevation everywhere but at an airport, and the database knows none
    /// for navaids and fixes.
    private var elevation: String? {
        let metres = airport?.elevationDatumM ?? point.elevationDatumM
        let isMeasured = (point.isPilotsOwn || point.kind == .planetarySite) && abs(metres) >= 0.5
        guard point.kind == .airport || isMeasured else { return nil }
        return PadPointWords.elevation(metres, on: controller.primaryBody)
    }

    private var longestRunway: String? {
        guard let airport, airport.longestRunwayM > 50 else { return nil }
        return PadFormat.feet(airport.longestRunwayM * 3.28084)
    }
}

/// Follows the aircraft, so it is a view of its own and leaves the rest of the sheet alone.
private struct PadPointMetrics: View {
    private struct Fact: Identifiable {
        let label: String
        let value: String
        var unit: String?

        var id: String { label }
    }

    let controller: FlightDeckController
    let point: NavigationPoint
    let elevation: String?
    let longestRunway: String?
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let facts = facts
        if !facts.isEmpty, textSize.isAccessibilitySize {
            ForEach(facts) { fact in
                PadDivider()
                PadReportValueRow(label: fact.label, value: [fact.value, fact.unit].compactMap { $0 }.joined(separator: " "))
            }
        } else if !facts.isEmpty {
            PadMetricGrid {
                ForEach(facts) { PadMetric(label: $0.label, value: $0.value, unit: $0.unit) }
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.large)
        }
    }

    private var facts: [Fact] {
        var facts: [Fact] = []
        if let way = PadWayFromAircraft(controller, latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg) {
            facts.append(Fact(label: "From here", value: PadPointWords.distance(way.distanceNm)))
            facts.append(Fact(
                label: way.isMagnetic ? "Bearing" : "True bearing", value: PadFormat.course(way.bearingDeg),
                unit: way.isMagnetic ? "magnetic" : nil
            ))
            if let time = way.time {
                facts.append(Fact(
                    label: way.isSpeedPlanned ? String(format: "Time at %.0f kt", way.speedKt) : "Time", value: time
                ))
            }
        }
        if let elevation { facts.append(Fact(label: "Elevation", value: elevation)) }
        if let longestRunway { facts.append(Fact(label: "Longest runway", value: longestRunway)) }
        return facts
    }
}
