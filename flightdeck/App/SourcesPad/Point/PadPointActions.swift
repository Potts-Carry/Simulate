import FlightDeckKit
import SwiftUI

/// What can be done with a point.
enum PadPointAction {
    case directTo, addToRoute, setDeparture, setDestination, showOnMap, showIn3D, crossAtBearing
    case setTime(Int64?)
}

/// What is done less often with a point than adding it to the route or flying there.
struct PadPointActions: View {
    let controller: FlightDeckController
    let point: NavigationPoint
    let isOnRoute: Bool
    let onAct: (PadPointAction) -> Void

    var body: some View {
        PadSection {
            PadActionRow(title: "Cross point at bearing…", detail: "Shown on the map before it joins the route") {
                onAct(.crossAtBearing)
            }
            PadDivider()
            PadTimeOnTargetRow(
                ident: point.identifier, utcS: controller.routeVisit(to: point)?.totUtcS, isNewToRoute: !isOnRoute
            ) { onAct(.setTime($0)) }
            PadDivider()
            PadActionRow(title: "Show on the map") { onAct(.showOnMap) }
            PadDivider()
            PadActionRow(title: "Show in 3D") { onAct(.showIn3D) }
            if !isDeparture {
                PadDivider()
                PadActionRow(title: "Set as departure", detail: departureEffect) { onAct(.setDeparture) }
            }
            if !isDestination {
                PadDivider()
                PadActionRow(title: "Set as destination", detail: destinationEffect) { onAct(.setDestination) }
            }
        }
    }

    // MARK: - What departure and destination would replace

    private var route: [FlightPlanWaypoint] { controller.flightPlanWaypoints }

    private var isDeparture: Bool { route.first?.ident == point.identifier }

    private var isDestination: Bool {
        route.count >= 2 && route.last { !$0.isMissedApproach }?.ident == point.identifier
    }

    private var departureEffect: String? {
        guard let first = route.first else { return nil }
        return first.kind == .airport ? "Replaces \(first.ident)" : "Goes before \(first.ident)"
    }

    private var destinationEffect: String? {
        guard let last = route.last else { return nil }
        if last.isMissedApproach { return "Goes after the missed approach" }
        return route.count >= 2 && last.kind == .airport ? "Replaces \(last.ident)" : "Goes after \(last.ident)"
    }
}
