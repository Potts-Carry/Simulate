import FlightDeckKit
import SwiftUI

/// Where the active route meets a point.
struct PadPointPass: Identifiable {
    enum Role: String { case departure = "Departure", destination = "Arrival", between = "Passing" }

    let waypoint: FlightPlanWaypoint
    let role: Role
    /// Position on the route, starting with one.
    let number: Int
    let count: Int
    let atUnix: Int64?
    let leg: NavLog.Leg?
    let isActive: Bool
    let isPassed: Bool

    var id: UUID { waypoint.id }
}

extension FlightDeckController {
    /// Every pass of the active route over the point. A round trip has two at its home airport.
    func passes(over point: NavigationPoint) -> [PadPointPass] {
        let route = Array(flightPlanWaypoints.prefix { !$0.isMissedApproach })
        let log = planEvaluation(for: .active)?.log
        return route.enumerated().compactMap { index, waypoint in
            // Identifiers repeat around the world, so the place has to agree as well.
            guard waypoint.pointKey == point.key || waypoint.ident == point.identifier,
                  abs(waypoint.latitudeDeg - point.latitudeDeg) < 0.05,
                  abs(waypoint.longitudeDeg - point.longitudeDeg) < 0.05 else { return nil }
            let leg = index > 0 ? log?.legs[safe: index - 1] : nil
            return PadPointPass(
                waypoint: waypoint,
                role: index == 0 ? .departure : index == route.count - 1 ? .destination : .between,
                number: index + 1, count: route.count,
                atUnix: index == 0 ? log?.departureUnix : leg?.etaUnix, leg: leg,
                isActive: index > 0 && index == activeWaypointIndex, isPassed: index < activeWaypointIndex - 1
            )
        }
    }
}

/// When the flight is at the point, how high, and in which wind.
struct PadPointOnRouteSection: View {
    let passes: [PadPointPass]

    var body: some View {
        PadSection("On your route", note: hasTimes ? "Times and wind come from the flight plan." : nil) {
            ForEach(passes) { pass in
                if pass.id != passes.first?.id { PadDivider() }
                PadReportValueRow(
                    label: pass.role.rawValue, value: pass.atUnix.map(PadFormat.zulu) ?? "Time not known",
                    detail: detail(pass)
                )
                if pass.waypoint.altitudeConstraint != .none || pass.waypoint.turnType == .flyOver
                    || pass.waypoint.turnDirection != .auto {
                    PadDivider()
                    PadReportValueRow(label: "Altitude and turn", value: PadRouteWords.altitudeAndTurn(pass.waypoint))
                }
                if let wind = pass.leg?.wind {
                    PadDivider()
                    PadReportValueRow(
                        label: "Wind on the way there",
                        value: "\(PadFormat.course(wind.fromTrueDeg)) true, \(String(format: "%.0f kt", wind.speedKt))",
                        detail: PadFormat.headwind(wind.headwindKt)
                    )
                }
            }
        }
    }

    private var hasTimes: Bool { passes.contains { $0.atUnix != nil } }

    private func detail(_ pass: PadPointPass) -> String {
        [
            pass.isActive ? "Flying to this point" : pass.isPassed ? "Passed" : nil,
            pass.atUnix.map { "\(PadFormat.local($0)) local time" },
            pass.role == .between ? pass.leg.map { "planned at \(PadFormat.nearest(100, $0.altitudeFt))" } : nil,
            PadRouteWords.roles(pass.waypoint.procedureRoleTag),
            "point \(pass.number) of \(pass.count)",
        ].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: ", ")
    }
}
