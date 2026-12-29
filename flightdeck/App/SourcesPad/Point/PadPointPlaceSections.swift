import FlightDeckKit
import SwiftUI

/// When the sun rises and sets at the point. Only the Earth has it worked out.
struct PadPointDaylightSection: View {
    let point: NavigationPoint

    var body: some View {
        PadSection("Daylight") { PadReportValueRow(label: "Sunrise and sunset today", value: daylight) }
    }

    private var daylight: String {
        let light = FlightPlanRustBridge.daylight(latDeg: point.latitudeDeg, lonDeg: point.longitudeDeg)
        let events = [light?.sunriseUnix, light?.sunsetUnix].compactMap { $0 }.map { PadFormat.zulu($0) }
        return events.isEmpty ? "None" : events.joined(separator: ", ")
    }
}

/// The closest airport to a point that is not one.
struct PadPointNearestAirportSection: View {
    let nearest: NearbyNavigationCandidate
    let onOpen: () -> Void

    var body: some View {
        PadSection("Nearest airport") {
            Button(action: onOpen) {
                PadReportValueRow(
                    label: nearest.point.identifier, value: PadPointWords.offset(nearest),
                    detail: nearest.point.pointName.isEmpty ? nil : nearest.point.pointName, opens: true
                )
            }
            .buttonStyle(.plain)
        }
    }
}
