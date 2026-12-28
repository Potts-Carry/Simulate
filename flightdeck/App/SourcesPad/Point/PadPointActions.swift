import FlightDeckKit
import SwiftUI

/// What can be done with a point.
enum PadPointAction {
    case directTo, addToRoute, setDeparture, setDestination, showOnMap, showIn3D, crossAtBearing
    case setTime(Int64?)
}

/// The actions, with the one that fits the phase of flight in front: on the ground a point is planned
/// into the route, in flight the aircraft turns to it.
struct PadPointActions: View {
    let controller: FlightDeckController
    let point: NavigationPoint
    let isOnRoute: Bool
    let onAct: (PadPointAction) -> Void

    private var isAirborne: Bool { (controller.latestFrame?.ownship.groundSpeedKt ?? 0) >= 35 }

    var body: some View {
        let leadsDirect = isAirborne || isOnRoute
        PadSection {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.small) { mainButtons(leadsDirect: leadsDirect) }
                VStack(spacing: PadStyle.Space.small) { mainButtons(leadsDirect: leadsDirect) }
            }
            .controlSize(.large)
            .padding(PadStyle.Space.large)
            PadDivider()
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

    @ViewBuilder
    private func mainButtons(leadsDirect: Bool) -> some View {
        if leadsDirect {
            button("Direct to", .directTo).buttonStyle(.borderedProminent)
            button(isOnRoute ? "Add again" : addTitle, .addToRoute).buttonStyle(.bordered)
        } else {
            button(addTitle, .addToRoute).buttonStyle(.borderedProminent)
            button("Direct to", .directTo).buttonStyle(.bordered)
        }
    }

    private func button(_ title: String, _ action: PadPointAction) -> some View {
        Button { onAct(action) } label: {
            Text(title).fixedSize().frame(maxWidth: .infinity)
        }
        .accessibilityLabel("\(title), \(point.identifier)")
    }

    private var addTitle: String {
        // The plan can show another route than the one that is flown, which this one changes.
        let route = controller.activeFplEditingSlot == .active ? "route" : "active route"
        return point.isPilotsOwn ? "Add to end of \(route)" : "Add to \(route)"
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
