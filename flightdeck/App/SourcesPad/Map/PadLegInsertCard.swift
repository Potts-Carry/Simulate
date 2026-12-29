import FlightDeckKit
import SwiftUI

/// Asks what to put into the dragged leg: the spot itself or a point near it.
struct PadLegInsertCard: View {
    let controller: FlightDeckController
    let insertion: PadLegInsertion
    let isInPlan: Bool
    let actions: PadMapSubjectActions

    @State private var search = ""
    @State private var category = NearbyNavigationCategory.all

    /// More would be farther away than the pilot has dragged the leg.
    private static let nearbyCount = 14

    var body: some View {
        PadMapCard(isInPlan: isInPlan, onClose: actions.close) {
            PadCardTitle(
                name: "Insert into route", detail: "Between \(insertion.leg.fromIdent) and \(insertion.leg.toIdent)"
            )
        } content: {
            VStack(alignment: .leading, spacing: PadStyle.Space.medium) {
                PadSection { spot }
                nearby
            }
        }
    }

    private var spot: some View {
        PadPlaceRow(
            symbol: insertion.spot.pointSymbol, hint: "Inserts it into the route", onTap: { insert(insertion.spot) }
        ) {
            Text("This spot").fontWeight(.semibold)
            PadSpotDistance(
                controller: controller, latitudeDeg: insertion.spot.latitudeDeg,
                longitudeDeg: insertion.spot.longitudeDeg
            )
            .font(.padDetail)
            .foregroundStyle(.secondary)
        } detail: {
            if let position {
                ViewThatFits(in: .horizontal) {
                    if let elevation { Text("\(position), \(elevation)") }
                    Text(position)
                }
            }
        } buttons: {
            details(insertion.spot, name: "this spot")
        }
    }

    /// The details of the spot have it to copy, and the elevation where a narrow card has no room for it.
    private var position: String? {
        controller.coordinateOptions(latDeg: insertion.spot.latitudeDeg, lonDeg: insertion.spot.longitudeDeg)
            .first(where: \.isDefault)?.value
    }

    private var elevation: String? {
        guard let metres = insertion.leg.dragElevationM, metres.isFinite else { return nil }
        return "elevation \(PadPointWords.elevation(metres, on: controller.primaryBody))"
    }

    @ViewBuilder
    private var nearby: some View {
        let found = matches
        if insertion.candidates.isEmpty {
            PadSection { PadPlaceholder(kind: .empty, title: "No charted points nearby") }
        } else {
            HStack(spacing: PadStyle.Space.medium) {
                searchField
                PadNearbyFilter(candidates: insertion.candidates, category: $category)
            }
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
        let found = insertion.candidates.inCategory(category).filter {
            text.isEmpty || $0.point.identifier.localizedCaseInsensitiveContains(text)
                || $0.point.name.localizedCaseInsensitiveContains(text)
        }
        return found.prefix(Self.nearbyCount)
    }

    private func details(_ point: NavigationPoint, name: String) -> some View {
        PadMapCardButton(symbol: "info.circle", label: "Details of \(name)") {
            actions.open(.point(point))
        }
    }

    private func insert(_ point: NavigationPoint) {
        let leg = "between \(insertion.leg.fromIdent) and \(insertion.leg.toIdent)"
        let isInserted = controller.insertFlightPlanPoint(point, beforeWaypointId: insertion.leg.toWaypointId)
        actions.finish(
            isInserted ? "Inserted \(point.identifier) \(leg)" : "The route has changed. The leg \(leg) is no longer in it."
        )
    }
}
