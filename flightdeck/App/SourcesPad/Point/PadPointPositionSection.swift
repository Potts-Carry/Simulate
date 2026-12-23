import FlightDeckKit
import SwiftUI

/// Where the point is, and its daylight.
struct PadPointPositionSection: View {
    let point: NavigationPoint
    let celestialBody: PrimaryCelestialBody

    var body: some View {
        PadSection(celestialBody == .earth ? "Position" : "Position on \(celestialBody.rawValue)") {
            coordinates
            if celestialBody == .earth {
                PadDivider()
                PadReportValueRow(label: "Sunrise and sunset today", value: daylight)
            }
        }
    }

    private var daylight: String {
        AviationAlmanac.sunriseSunsetUtc(latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg)
            .map { "\($0.sunriseUtc), \($0.sunsetUtc)" } ?? "None"
    }

    private var coordinates: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: PadStyle.Space.medium) {
                Text("Coordinates").font(.padBody).fixedSize()
                Spacer(minLength: PadStyle.Space.medium)
                notations(.trailing).fixedSize()
            }
            VStack(alignment: .leading, spacing: 2) {
                Text("Coordinates").font(.padBody)
                notations(.leading)
            }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }

    private func notations(_ alignment: HorizontalAlignment) -> some View {
        VStack(alignment: alignment, spacing: 2) {
            Text(PadPointWords.degreesAndMinutes(point.latitudeDeg, point.longitudeDeg))
            Text(String(format: "%.5f, %.5f", point.latitudeDeg, point.longitudeDeg))
        }
        .font(.padCode)
        .foregroundStyle(.secondary)
        .textSelection(.enabled)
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
