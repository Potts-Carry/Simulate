import FlightDeckKit
import SwiftUI

/// The spot of the map the pilot has pressed and held, and what is known about it.
struct MapHoldSelection: Identifiable, Equatable {
    let id = UUID()
    var screenPoint: CGPoint
    var latitudeDeg: Double
    var longitudeDeg: Double
    var groundElevationMeters: Double
    var heldPoint: NavigationPoint
    var candidates: [NearbyNavigationCandidate]
    var airspaces: [InspectedAirspace] = []
    var activeHazards: [BriefingAttentionItem] = []
}

/// Marks the held spot and shows a card beside it: what can be done with the spot, what to look out
/// for there, and the points around it.
struct PadMapHoldOverlay: View {
    let controller: FlightDeckController
    let selection: MapHoldSelection
    let viewportSize: CGSize
    let onDismiss: () -> Void
    let onInspectDetails: (NavigationPoint) -> Void
    var selectedAirspaceId: String?
    var onSelectAirspace: (InspectedAirspace?) -> Void = { _ in }
    var onInspectAirspace: (InspectedAirspace) -> Void = { _ in }
    var onFocus3D: (Double, Double) -> Void = { _, _ in }
    let onBanner: (String) -> Void

    @State private var category = NearbyNavigationCategory.all

    var body: some View {
        ZStack {
            PadMapCrosshair().position(selection.screenPoint)
            PadMapCard(spot: selection.screenPoint, viewport: viewportSize) {
                VStack(alignment: .leading, spacing: 0) {
                    PadMapCardHeader(onClose: onDismiss) { place }
                    PadFittedScroll {
                        VStack(alignment: .leading, spacing: PadStyle.Space.section) {
                            PadMapHoldActions(
                                controller: controller, selection: selection,
                                onInspectDetails: { inspect(selection.heldPoint) },
                                onFocus3D: {
                                    onDismiss()
                                    onFocus3D(selection.latitudeDeg, selection.longitudeDeg)
                                },
                                onDone: finish
                            )
                            if !selection.activeHazards.isEmpty {
                                PadMapHoldHazards(controller: controller, hazards: selection.activeHazards)
                            }
                            if !selection.airspaces.isEmpty {
                                PadMapHoldAirspaces(
                                    airspaces: selection.airspaces, selectedId: selectedAirspaceId,
                                    onSelect: onSelectAirspace, onInspect: onInspectAirspace
                                )
                            }
                            nearby
                        }
                        .padding(.horizontal, PadStyle.Space.medium)
                        .padding(.bottom, PadStyle.Space.large)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private var place: some View {
        Text("This spot").font(.padSection).accessibilityAddTraits(.isHeader)
        PadCopyableCoordinate(
            controller: controller, name: "This spot",
            latitudeDeg: selection.latitudeDeg, longitudeDeg: selection.longitudeDeg
        )
        .padding(.vertical, -PadStyle.Space.small)
        Group {
            PadSpotFromAircraft(
                controller: controller, latitudeDeg: selection.latitudeDeg, longitudeDeg: selection.longitudeDeg
            )
            if let elevation {
                Text("Elevation \(elevation)")
            }
        }
        .font(.padNote)
        .foregroundStyle(.secondary)
    }

    /// A place that was typed instead of touched has no terrain height and carries zero.
    private var elevation: String? {
        let metres = selection.groundElevationMeters
        guard metres.isFinite, metres != 0 else { return nil }
        return PadPointWords.elevation(metres, on: controller.primaryBody)
    }

    // MARK: - Points around the spot

    @ViewBuilder
    private var nearby: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
            Text("Nearby")
                .font(.padSection)
                .padding(.horizontal, PadStyle.Space.large)
                .accessibilityAddTraits(.isHeader)
            if selection.candidates.isEmpty {
                PadSection {
                    PadPlaceholder(
                        kind: .empty, title: "No charted points nearby", message: "You can still use the spot itself."
                    )
                }
            } else {
                PadNearbyFilter(candidates: selection.candidates, category: $category)
                if category == .all {
                    ForEach([NearbyNavigationCategory.airports, .navaids, .waypoints]) { kind in
                        // The nearest of each kind. The filter shows the others.
                        rows(selection.candidates.inCategory(kind).prefix(kind == .waypoints ? 6 : 5))
                    }
                } else {
                    rows(selection.candidates.inCategory(category)[...])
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
                        inspect(point)
                    } buttons: {
                        PadMapCardButton(symbol: "plus", label: "Add \(point.identifier) to the route") { add(point) }
                        PadMapCardButton(symbol: "arrow.right", label: "Fly direct to \(point.identifier)") {
                            controller.directToNavigationPoint(point)
                            finish("Flying direct to \(point.identifier)")
                        }
                    }
                }
            }
        }
    }

    private func inspect(_ point: NavigationPoint) {
        onDismiss()
        onInspectDetails(point)
    }

    private func add(_ point: NavigationPoint) {
        if point.isPilotsOwn {
            controller.appendFlightPlanPoint(point)
            finish("Added \(point.identifier) to the end of the route")
        } else {
            finish(controller.insertFlightPlanPointOptimally(point).note)
        }
    }

    private func finish(_ text: String) {
        onBanner(text)
        onDismiss()
    }
}
