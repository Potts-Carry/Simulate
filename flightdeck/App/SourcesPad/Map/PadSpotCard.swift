import FlightDeckKit
import SwiftUI

/// What can be done with a held spot, what to look out for there, and the points around it.
struct PadSpotCard: View {
    let controller: FlightDeckController
    let spot: PadHeldSpot
    let back: (name: String, action: () -> Void)?
    let isInPlan: Bool
    let actions: PadMapSubjectActions

    @State private var category = NearbyNavigationCategory.all

    private var point: NavigationPoint { spot.point }

    var body: some View {
        PadMapCard(isInPlan: isInPlan, actions: buttons, onClose: actions.close) {
            PadCardTitle(symbol: point.pointSymbol, name: point.shownName, back: back)
        } more: {
            PadSpotMenu(controller: controller, spot: spot, actions: actions)
        } content: {
            place
            if !spot.hazards.isEmpty { PadSpotHazards(controller: controller, hazards: spot.hazards) }
            if !spot.airspaces.isEmpty {
                PadSpotAirspaces(airspaces: spot.airspaces, selectedId: spot.outlinedAirspaceId) { airspace in
                    var outlined = spot
                    outlined.outlinedAirspaceId = airspace?.id
                    actions.update(.spot(outlined))
                } onInspect: { actions.open(.airspace($0)) }
            }
            nearby
        }
    }

    private var buttons: [PadCardAction] {
        .route(for: point.shownName, leadsDirect: controller.isOwnshipAirborne) {
            controller.appendFlightPlanPoint(point)
            actions.finish("Added \(point.identifier) to the end of the route")
        } direct: {
            controller.directToNavigationPoint(point)
            actions.finish("Flying direct to \(point.identifier)")
        }
    }

    private var place: some View {
        VStack(alignment: .leading, spacing: 2) {
            PadCopyableCoordinate(
                controller: controller, name: point.shownName, latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg
            )
            Group {
                PadSpotFromAircraft(
                    controller: controller, latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg
                )
                if let elevation { Text("Elevation \(elevation)") }
            }
            .font(.padDetail)
            .foregroundStyle(.secondary)
        }
        .fixedSize(horizontal: false, vertical: true)
    }

    /// A place that was typed instead of touched has no terrain height and carries zero.
    private var elevation: String? {
        let metres = point.elevationDatumM
        guard metres.isFinite, metres != 0 else { return nil }
        return PadPointWords.elevation(metres, on: controller.primaryBody)
    }

    // MARK: - Points around the spot

    @ViewBuilder
    private var nearby: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            HStack(spacing: PadStyle.Space.small) {
                Text("Nearby").font(.padSection).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 0)
                if !spot.candidates.isEmpty { PadNearbyFilter(candidates: spot.candidates, category: $category) }
            }
            .frame(minHeight: PadStyle.target)
            .padding(.horizontal, PadStyle.Space.large)
            if spot.candidates.isEmpty {
                PadSection {
                    PadPlaceholder(
                        kind: .empty, title: "No charted points nearby", message: "You can still use the spot itself."
                    )
                }
            } else {
                if category == .all {
                    ForEach([NearbyNavigationCategory.airports, .navaids, .waypoints]) { kind in
                        // The nearest of each kind. The filter shows the others.
                        rows(spot.candidates.inCategory(kind).prefix(kind == .waypoints ? 6 : 5))
                    }
                } else {
                    rows(spot.candidates.inCategory(category)[...])
                }
            }
        }
    }

    @ViewBuilder
    private func rows(_ candidates: ArraySlice<NearbyNavigationCandidate>) -> some View {
        if !candidates.isEmpty {
            PadSection {
                ForEach(candidates) { candidate in
                    if candidate.id != candidates.first?.id { PadDivider() }
                    let point = candidate.point
                    PadNearbyPointRow(candidate: candidate, hint: "Shows the details") {
                        actions.open(.point(point))
                    } buttons: {
                        PadMapCardButton(symbol: "plus", label: "Add \(point.identifier) to the route") { add(point) }
                        PadMapCardButton(symbol: "arrow.turn.up.right", label: "Fly direct to \(point.identifier)") {
                            controller.directToNavigationPoint(point)
                            actions.finish("Flying direct to \(point.identifier)")
                        }
                    }
                }
            }
        }
    }

    private func add(_ point: NavigationPoint) {
        if point.isPilotsOwn {
            controller.appendFlightPlanPoint(point)
            actions.finish("Added \(point.identifier) to the end of the route")
        } else {
            actions.finish(controller.insertFlightPlanPointOptimally(point).note)
        }
    }
}
