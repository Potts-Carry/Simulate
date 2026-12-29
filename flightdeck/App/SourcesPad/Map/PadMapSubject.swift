import FlightDeckKit
import SwiftUI

/// What the pilot looks at on the map. There is one at a time, and it is always shown in the same place.
enum PadMapSubject: Hashable {
    case point(NavigationPoint)
    case airspace(InspectedAirspace)
    case spot(PadHeldSpot)
    /// Asks what to put into a leg of the route.
    case insertion(PadLegInsertion)
    /// Sets up a leg that crosses a point.
    case crossing(PadPointTools.Crossing)

    /// Stays the same when only something about the subject changes, such as the name of a waypoint.
    var identity: String {
        switch self {
        case let .point(point): "point \(point.kind) \(point.latitudeDeg) \(point.longitudeDeg)"
        case let .airspace(airspace): "airspace \(airspace.airspaceKey)"
        case let .spot(spot): "spot \(spot.id)"
        case let .insertion(insertion): "insertion \(insertion.id)"
        case let .crossing(crossing): "crossing \(crossing.id)"
        }
    }

    /// What it is called inside a sentence, as on the button that leads back to it.
    var name: String {
        switch self {
        case let .point(point): point.isNamedByPosition ? "this spot" : point.identifier
        case let .airspace(airspace): airspace.ident.isEmpty ? airspace.name : airspace.ident
        case let .spot(spot): spot.point.isNamedByPosition ? "this spot" : spot.point.identifier
        case .insertion: "the leg"
        case let .crossing(crossing): crossing.target.ident
        }
    }

    /// Where it is, for one that has to be in sight.
    var place: MapPlace? {
        switch self {
        case let .point(point): MapPlace(latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg)
        case let .spot(spot): MapPlace(latitudeDeg: spot.point.latitudeDeg, longitudeDeg: spot.point.longitudeDeg)
        case let .insertion(insertion):
            MapPlace(latitudeDeg: insertion.leg.dragLatDeg, longitudeDeg: insertion.leg.dragLonDeg)
        // Larger than the map, or brought into view with its leg.
        case .airspace, .crossing: nil
        }
    }

    /// The leg of the route that is bent to a spot while the pilot chooses what goes there.
    var bentLeg: PadRubberBandPreview? {
        if case let .insertion(insertion) = self { insertion.leg } else { nil }
    }

    /// The airspace to outline on the map.
    var outlinedAirspace: InspectedAirspace? {
        switch self {
        case let .airspace(airspace): airspace
        case let .spot(spot): spot.airspaces.first { $0.id == spot.outlinedAirspaceId }
        case .point, .insertion, .crossing: nil
        }
    }

    /// The same subject with the flight restrictions as they are now. Nil for a restriction that is gone.
    @MainActor
    func withPresentRestrictions(_ controller: FlightDeckController) -> PadMapSubject? {
        switch self {
        case var .spot(spot):
            let outlined = spot.airspaces.first { $0.id == spot.outlinedAirspaceId }
            spot.airspaces = controller.airspacesAtPoint(
                latitudeDeg: spot.point.latitudeDeg, longitudeDeg: spot.point.longitudeDeg
            )
            spot.outlinedAirspaceId = spot.airspaces.first { $0.airspaceKey == outlined?.airspaceKey }?.id
            return .spot(spot)
        case let .airspace(airspace) where airspace.classCode == "TFR":
            return controller.airspacesAtPoint(latitudeDeg: airspace.centerLat, longitudeDeg: airspace.centerLon)
                .first { $0.airspaceKey == airspace.airspaceKey }.map(PadMapSubject.airspace)
        case .point, .airspace, .insertion, .crossing: return self
        }
    }
}

/// A subject, and those the pilot came from to get to it.
struct PadMapVisit: Hashable {
    var subject: PadMapSubject
    private(set) var earlier: [PadMapSubject] = []

    init(_ subject: PadMapSubject) { self.subject = subject }

    /// Goes on to `next`, with a way back.
    func going(to next: PadMapSubject) -> PadMapVisit {
        var visit = PadMapVisit(next)
        visit.earlier = earlier + [subject]
        return visit
    }

    /// The place that the map marks. A bent leg shows its place itself, and an airspace has its outline: the mark stays at
    /// the spot where the airspace was looked up.
    var selectedPlace: SelectedMapPlace? {
        switch subject {
        case let .point(point): subject.place.map { SelectedMapPlace($0, ident: point.signName) }
        case let .spot(spot): subject.place.map { SelectedMapPlace($0, ident: spot.point.signName) }
        case let .crossing(crossing): SelectedMapPlace(MapPlace(crossing.target), ident: crossing.target.ident)
        case .airspace: back?.selectedPlace
        case .insertion: nil
        }
    }

    /// The subject before this one, or nil at the first.
    var back: PadMapVisit? {
        guard let last = earlier.last else { return nil }
        var visit = PadMapVisit(last)
        visit.earlier = earlier.dropLast()
        return visit
    }

    /// The same visit with the flight restrictions as they are now, or nil when it is to one that is gone.
    @MainActor
    func withPresentRestrictions(_ controller: FlightDeckController) -> PadMapVisit? {
        guard let subject = subject.withPresentRestrictions(controller) else { return nil }
        var visit = self
        visit.subject = subject
        return visit
    }
}

/// A spot of the map that the pilot has pressed and held or has typed, and what is known about it.
struct PadHeldSpot: Identifiable, Hashable {
    let id = UUID()
    let point: NavigationPoint
    let candidates: [NearbyNavigationCandidate]
    var airspaces: [InspectedAirspace]
    let hazards: [BriefingAttentionItem]
    var outlinedAirspaceId: String?

    func hash(into hasher: inout Hasher) { hasher.combine(id) }
}

/// A leg of the route that the pilot has dragged to a spot of the map.
struct PadLegInsertion: Identifiable, Hashable {
    let id = UUID()
    let leg: PadRubberBandPreview
    let spot: NavigationPoint
    let candidates: [NearbyNavigationCandidate]

    func hash(into hasher: inout Hasher) { hasher.combine(id) }
}

extension FlightDeckController {
    /// The spot at a position, with everything known around it.
    func heldSpot(latitudeDeg: Double, longitudeDeg: Double, elevationM: Double) -> PadHeldSpot {
        heldSpot(at: makeHeldCoordinatePoint(
            latitudeDeg: latitudeDeg, longitudeDeg: longitudeDeg, groundElevationMeters: elevationM
        ))
    }

    func heldSpot(at point: NavigationPoint) -> PadHeldSpot {
        PadHeldSpot(
            point: point,
            candidates: nearbyNavigationCandidates(latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg),
            airspaces: airspacesAtPoint(latitudeDeg: point.latitudeDeg, longitudeDeg: point.longitudeDeg),
            hazards: briefingItems(near: point)
        )
    }

    /// What can be put into a leg where it was dropped.
    func insertion(into leg: PadRubberBandPreview) -> PadLegInsertion {
        PadLegInsertion(
            leg: leg,
            spot: makeHeldCoordinatePoint(
                latitudeDeg: leg.dragLatDeg, longitudeDeg: leg.dragLonDeg,
                groundElevationMeters: leg.dragElevationM ?? 0
            ),
            candidates: nearbyNavigationCandidates(latitudeDeg: leg.dragLatDeg, longitudeDeg: leg.dragLonDeg)
        )
    }

    /// Items of the briefing within 20 NM.
    private func briefingItems(near point: NavigationPoint) -> [BriefingAttentionItem] {
        let radiusM = max(bodyParameters.renderRadiusMeters, 1_000)
        return (activeBriefing?.attentionItems ?? []).filter { item in
            guard let latitude = item.latitudeDeg, let longitude = item.longitudeDeg else { return false }
            return RouteLegMetrics.between(
                lat1Deg: point.latitudeDeg, lon1Deg: point.longitudeDeg, lat2Deg: latitude, lon2Deg: longitude,
                radiusMeters: radiusM
            ).distanceNauticalMiles <= 20
        }
    }
}
