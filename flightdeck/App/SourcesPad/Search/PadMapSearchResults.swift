import FlightDeckKit
import SwiftUI

/// What a search found, or what was found before while nothing is typed.
struct PadMapSearchResults: View {
    struct Found {
        /// The typed words, when they read as a route.
        var route: [String]?
        var points: [NavigationPoint] = []
        var airspaces: [InspectedAirspace] = []

        var isEmpty: Bool { route == nil && points.isEmpty && airspaces.isEmpty }
    }

    enum Choice {
        case route([String]), point(NavigationPoint), airspace(InspectedAirspace), recent(PadRecentSearch)
    }

    let controller: FlightDeckController
    let query: String
    let found: Found
    let recents: [PadRecentSearch]
    let onPick: (Choice) -> Void
    let onClearRecents: () -> Void

    var body: some View {
        // Without this the panel takes the full height even for one row.
        ViewThatFits(in: .vertical) {
            sections
            ScrollView { sections }.scrollDismissesKeyboard(.interactively)
        }
        .padFloatingPanel()
    }

    private var sections: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.section) {
            if query.trimmingCharacters(in: .whitespaces).isEmpty {
                recent
            } else if found.isEmpty {
                PadPlaceholder(kind: .empty, title: "Nothing found", message: nothingFoundReason)
            } else {
                if let route = found.route { self.route(route) }
                if !found.points.isEmpty { points }
                if !found.airspaces.isEmpty { airspaces }
            }
        }
        .padding(PadStyle.Space.medium)
    }

    private var nothingFoundReason: String {
        let isOnEarth = controller.primaryBody == .earth
        return (isOnEarth ? FlightPlanRustBridge.describeMissingStation(
            query, isNavdataCurrent: controller.isEarthNavdataUsable
        ) : nil) ?? "Try an identifier, a name or a coordinate."
    }

    @ViewBuilder
    private var recent: some View {
        if recents.isEmpty {
            PadPlaceholder(
                kind: .empty, title: "Search the map",
                message: "Airports, navaids, fixes and airspace by identifier or name, a radial such as SBJ090015, "
                    + "a coordinate, or a whole route."
            )
        } else {
            PadSection("Recent") {
                rows(recents) { recent in
                    row(symbol: recent.kind == .airspace ? "shield" : "clock", title: recent.title, detail: recent.subtitle) {
                        onPick(.recent(recent))
                    }
                }
            } accessory: {
                Button("Clear", action: onClearRecents).font(.padDetail).foregroundStyle(PadTheme.accent)
            }
        }
    }

    private func route(_ words: [String]) -> some View {
        PadSection {
            row(
                symbol: "point.topleft.down.curvedto.point.bottomright.up", title: "Plan this route",
                detail: words.joined(separator: " ")
            ) { onPick(.route(words)) }
        }
    }

    private var points: some View {
        PadSection("Places") {
            rows(found.points) { point in
                row(
                    symbol: point.kind.routeSymbol, title: point.identifier,
                    detail: [point.name == point.identifier ? "" : point.name, point.kind.routeTitle]
                        .filter { !$0.isEmpty }.joined(separator: " · "),
                    value: distance(to: point)
                ) { onPick(.point(point)) }
            }
        }
    }

    private var airspaces: some View {
        PadSection("Airspace") {
            rows(found.airspaces) { airspace in
                Button { onPick(.airspace(airspace)) } label: { PadAirspaceRowLabel(airspace: airspace).padRow() }
                    .buttonStyle(.plain)
            }
        }
    }

    private func rows<Item: Identifiable>(
        _ items: [Item], @ViewBuilder content: @escaping (Item) -> some View
    ) -> some View {
        ForEach(Array(items.enumerated()), id: \.element.id) { index, item in
            if index > 0 { PadDivider() }
            content(item)
        }
    }

    private func row(
        symbol: String, title: String, detail: String, value: String? = nil, action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: PadStyle.Space.medium) {
                Image(systemName: symbol)
                    .font(.padDetail)
                    .foregroundStyle(.secondary)
                    .frame(minWidth: 24)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.padBody.weight(.semibold))
                    if !detail.isEmpty {
                        Text(detail).font(.padNote).foregroundStyle(.secondary).lineLimit(2)
                    }
                }
                Spacer(minLength: PadStyle.Space.small)
                if let value { Text(value).font(.padDetail).foregroundStyle(.secondary).fixedSize() }
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }

    /// Distance from the aircraft, once its position is known.
    private func distance(to point: NavigationPoint) -> String? {
        guard let ownship = controller.latestFrame?.ownship, let latitude = ownship.latitudeDeg,
              let longitude = ownship.longitudeDeg else { return nil }
        let leg = RouteLegMetrics.between(
            lat1Deg: latitude, lon1Deg: longitude, lat2Deg: point.latitudeDeg, lon2Deg: point.longitudeDeg,
            radiusMeters: controller.bodyParameters.renderRadiusMeters
        )
        return PadRouteWords.distance(leg.distanceNauticalMiles)
    }
}
