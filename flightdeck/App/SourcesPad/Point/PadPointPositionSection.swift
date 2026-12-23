import FlightDeckKit
import SwiftUI

/// Where the point is, and its daylight.
struct PadPointPositionSection: View {
    let controller: FlightDeckController
    let point: NavigationPoint

    var body: some View {
        let celestialBody = controller.primaryBody
        PadSection(celestialBody == .earth ? "Position" : "Position on \(celestialBody.rawValue)") {
            coordinates
            if celestialBody == .earth {
                PadDivider()
                PadReportValueRow(label: "Sunrise and sunset today", value: daylight)
            }
        }
    }

    private var daylight: String {
        let light = FlightPlanRustBridge.daylight(latDeg: point.latitudeDeg, lonDeg: point.longitudeDeg)
        let events = [light?.sunriseUnix, light?.sunsetUnix].compactMap { $0 }.map { PadFormat.zulu($0) }
        return events.isEmpty ? "None" : events.joined(separator: ", ")
    }

    private var coordinates: some View {
        PadControlRow(label: "Coordinates", detail: "Hold for other formats") {
            PadCopyableCoordinate(
                controller: controller, name: point.identifier,
                latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg
            )
        }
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
