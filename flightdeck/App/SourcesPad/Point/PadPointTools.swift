import FlightDeckKit
import SwiftUI

/// What the pilot sets up at a point while looking at the map. The sheets and cards about points
/// start it here, and the map shows it.
@MainActor
@Observable
final class PadPointTools {
    struct Crossing: Identifiable, Equatable {
        let id = UUID()
        let target: FlightPlanWaypoint
    }

    /// The point to cross on a bearing.
    private(set) var crossing: Crossing?
    /// Guidance the pilot has closed. It stays away until it leads to another point or time.
    private var closedTarget: String?

    func startCrossing(_ target: FlightPlanWaypoint) {
        crossing = Crossing(target: target)
    }

    func endCrossing() {
        crossing = nil
    }

    func isClosed(_ guidance: TimeOnTargetSolution.Guidance) -> Bool { closedTarget == Self.key(guidance) }

    func close(_ guidance: TimeOnTargetSolution.Guidance) { closedTarget = Self.key(guidance) }

    func reopenGuidance() { closedTarget = nil }

    private static func key(_ guidance: TimeOnTargetSolution.Guidance) -> String {
        "\(guidance.waypointId)|\(guidance.totUtcS)"
    }
}

extension FlightDeckController {
    /// The visit of the active route to a point that is still to come, or else the last one.
    func routeVisit(to point: NavigationPoint) -> FlightPlanWaypoint? {
        let passes = passes(over: point)
        return (passes.first { !$0.isPassed } ?? passes.last)?.waypoint
    }

    /// Sets the time at a point, which joins the route when it is not in it. Returns what was done.
    func setTimeOnTarget(at point: NavigationPoint, utcS: Int64?) -> String {
        guard let utcS else {
            if let visit = routeVisit(to: point) { setTimeOnTarget(waypointId: visit.id, utcS: nil) }
            return "\(point.identifier) has no time on target"
        }
        let time = "Time on target at \(point.identifier) is \(Self.clock(utcS: utcS, isLocal: false))"
        if let visit = routeVisit(to: point) {
            setTimeOnTarget(waypointId: visit.id, utcS: utcS)
            return time
        }
        return "\(insertFlightPlanPointOptimally(point, totUtcS: utcS).note). \(time)"
    }
}
