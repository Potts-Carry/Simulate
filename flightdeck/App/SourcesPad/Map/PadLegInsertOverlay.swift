import FlightDeckKit
import SwiftUI

/// A leg of the route that the pilot has dragged to a spot of the map.
struct LegInsertSelection: Identifiable, Equatable {
    let id = UUID()
    let fromWaypointId: UUID
    let toWaypointId: UUID
    let routeRevision: UInt64
    let fromIdent: String
    let toIdent: String
    var screenPoint: CGPoint
    var latitudeDeg: Double
    var longitudeDeg: Double
    var groundElevationMeters: Double
    var heldPoint: NavigationPoint
    var candidates: [NearbyNavigationCandidate]
}

/// Asks what to put into the dragged leg: the spot itself or a point near it.
struct PadLegInsertOverlay: View {
    let controller: FlightDeckController
    let selection: LegInsertSelection
    let viewportSize: CGSize
    let onDismiss: () -> Void
    let onInspectDetails: (NavigationPoint) -> Void
    let onBanner: (String) -> Void

    @State private var search = ""
    @State private var category = NearbyNavigationCategory.all

    /// More would be farther away than the pilot has dragged the leg.
    private static let nearbyCount = 14

    var body: some View {
        ZStack {
            Color.clear
                .contentShape(Rectangle())
                .ignoresSafeArea()
                .onTapGesture(perform: onDismiss)
                .accessibilityHidden(true)
            PadMapCard(spot: selection.screenPoint, viewport: viewportSize) {
                VStack(alignment: .leading, spacing: 0) {
                    PadMapCardHeader(onClose: onDismiss) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Insert into route").font(.padSection)
                            Text("Between \(selection.fromIdent) and \(selection.toIdent)")
                                .font(.padDetail)
                                .foregroundStyle(.secondary)
                        }
                        .accessibilityElement(children: .combine)
                        .accessibilityAddTraits(.isHeader)
                    }
                    PadFittedScroll {
                        VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
                            PadSection {
                                spot
                                PadDivider()
                                PadCopyableCoordinate(
                                    controller: controller, name: "This spot",
                                    latitudeDeg: selection.latitudeDeg, longitudeDeg: selection.longitudeDeg
                                )
                                .padding(.horizontal, PadStyle.Space.large)
                            }
                            nearby
                        }
                        .padding(.horizontal, PadStyle.Space.medium)
                        .padding(.bottom, PadStyle.Space.large)
                    }
                    .scrollDismissesKeyboard(.immediately)
                }
            }
        }
    }

    private var spot: some View {
        HStack(spacing: 0) {
            Button { insert(selection.heldPoint) } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("This spot").font(.padBody.weight(.semibold))
                    Group {
                        PadSpotFromAircraft(
                            controller: controller, latitudeDeg: selection.latitudeDeg,
                            longitudeDeg: selection.longitudeDeg
                        )
                        if selection.groundElevationMeters.isFinite {
                            let height = PadPointWords.elevation(selection.groundElevationMeters, on: controller.primaryBody)
                            Text("Elevation \(height)")
                        }
                    }
                    .font(.padNote)
                    .foregroundStyle(.secondary)
                }
                .multilineTextAlignment(.leading)
                .padding(.vertical, PadStyle.Space.small)
                .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
                .contentShape(Rectangle())
                .accessibilityElement(children: .combine)
            }
            .buttonStyle(.plain)
            .accessibilityHint("Inserts it into the route")
            details(selection.heldPoint, name: "this spot")
        }
        .padding(.leading, PadStyle.Space.large)
        .padding(.trailing, PadStyle.Space.tight)
    }

    @ViewBuilder
    private var nearby: some View {
        let found = matches
        if selection.candidates.isEmpty {
            PadSection { PadPlaceholder(kind: .empty, title: "No charted points nearby") }
        } else {
            searchField
            PadNearbyFilter(candidates: selection.candidates, category: $category)
            if found.isEmpty {
                PadSection { PadPlaceholder(kind: .empty, title: "Nothing nearby matches") }
            } else {
                PadSection {
                    ForEach(found) { candidate in
                        if candidate.id != found.first?.id { PadDivider() }
                        PadNearbyPointRow(candidate: candidate, hint: "Inserts it into the route") {
                            insert(candidate.point)
                        } buttons: {
                            details(candidate.point, name: candidate.point.identifier)
                        }
                    }
                }
            }
        }
    }

    private var searchField: some View {
        HStack(spacing: PadStyle.Space.small) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            TextField("Search the points nearby", text: $search)
                .textInputAutocapitalization(.characters)
                .autocorrectionDisabled()
            if !search.isEmpty {
                PadMapCardButton(symbol: "xmark.circle.fill", label: "Clear search") { search = "" }
            }
        }
        .font(.padBody)
        .padding(.leading, PadStyle.Space.medium)
        .frame(minHeight: PadStyle.target)
        .padField()
    }

    private var matches: ArraySlice<NearbyNavigationCandidate> {
        let text = search.trimmingCharacters(in: .whitespacesAndNewlines)
        let found = selection.candidates.inCategory(category).filter {
            text.isEmpty || $0.point.identifier.localizedCaseInsensitiveContains(text)
                || $0.point.name.localizedCaseInsensitiveContains(text)
        }
        return found.prefix(Self.nearbyCount)
    }

    private func details(_ point: NavigationPoint, name: String) -> some View {
        PadMapCardButton(symbol: "info.circle", label: "Details of \(name)") {
            onDismiss()
            onInspectDetails(point)
        }
    }

    private func insert(_ point: NavigationPoint) {
        let leg = "between \(selection.fromIdent) and \(selection.toIdent)"
        let isInserted = controller.insertFlightPlanPoint(point, beforeWaypointId: selection.toWaypointId)
        onBanner(
            isInserted ? "Inserted \(point.identifier) \(leg)" : "The route has changed. The leg \(leg) is no longer in it."
        )
        onDismiss()
    }
}
