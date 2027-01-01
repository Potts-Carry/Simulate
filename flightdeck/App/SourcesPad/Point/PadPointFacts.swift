import FlightDeckKit
import SwiftUI

/// Where the point is, how far it is from the aircraft, and how high.
struct PadPointFacts: View {
    let controller: FlightDeckController
    let point: NavigationPoint
    let airport: ResolvedAirport?

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.small) {
            PadCopyableCoordinate(
                controller: controller, name: point.shownName,
                latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg
            )
            PadPointMetrics(controller: controller, point: point, elevation: elevation, longestRunway: longestRunway)
        }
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

/// Follows the aircraft, so it is a view of its own and leaves the rest of the card alone.
private struct PadPointMetrics: View {
    private struct Fact: Identifiable {
        let label: String
        let value: String?
        var unit: String?
        var usual = ""

        var id: String { label }
    }

    let controller: FlightDeckController
    let point: NavigationPoint
    let elevation: String?
    let longestRunway: String?
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let facts = facts
        PadSection {
            if textSize.isAccessibilitySize {
                ForEach(facts) { fact in
                    if fact.id != facts.first?.id { PadDivider() }
                    PadReportValueRow(
                        label: fact.label, value: [fact.value ?? "–", fact.unit].compactMap { $0 }.joined(separator: " ")
                    )
                }
            } else {
                PadMetricGrid {
                    ForEach(facts) { PadMetric(label: $0.label, value: $0.value, unit: $0.unit, usual: $0.usual) }
                }
                .padding(PadStyle.Space.large)
            }
        }
    }

    private var facts: [Fact] {
        // The first three stay when the position of the aircraft is lost, or the card would move under the finger.
        let way = PadWayFromAircraft(controller, latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg)
        let isMagnetic = way?.isMagnetic ?? (controller.primaryBody == .earth)
        var facts = [
            Fact(label: "From here", value: way.map { PadPointWords.distance($0.distanceNm) }, usual: "888 NM"),
            Fact(
                label: isMagnetic ? "Bearing" : "True bearing", value: way.map { PadFormat.course($0.bearingDeg) },
                unit: isMagnetic ? "magnetic" : nil, usual: "888°"
            ),
            Fact(
                label: way.map { $0.isSpeedPlanned ? String(format: "Time at %.0f kt", $0.speedKt) : "Time" } ?? "Time",
                value: way?.time, usual: "88 min"
            ),
        ]
        if let elevation { facts.append(Fact(label: "Elevation", value: elevation)) }
        if let longestRunway { facts.append(Fact(label: "Longest runway", value: longestRunway)) }
        return facts
    }
}
