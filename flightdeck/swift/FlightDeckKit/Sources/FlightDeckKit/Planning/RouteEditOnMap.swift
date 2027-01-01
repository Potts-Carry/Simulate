import Foundation
import flightdeck_ffiFFI

/// A place on the map, in degrees.
public struct MapPlace: Equatable, Sendable {
    public let latitudeDeg: Double
    public let longitudeDeg: Double

    public init(latitudeDeg: Double, longitudeDeg: Double) {
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
    }

    public init(_ waypoint: FlightPlanWaypoint) {
        self.init(latitudeDeg: waypoint.latitudeDeg, longitudeDeg: waypoint.longitudeDeg)
    }
}

/// The place that the pilot has selected on the map.
public struct SelectedMapPlace: Equatable, Sendable {
    public let place: MapPlace
    /// What it is called, or empty for a spot without a name.
    public let ident: String

    public init(_ place: MapPlace, ident: String = "") {
        self.place = place
        self.ident = ident
    }
}

/// What lies over the map at its edges, in points. The map looks at the middle between.
public struct MapCover: Equatable, Sendable {
    public var top: Double
    public var left: Double
    public var bottom: Double
    public var right: Double

    public init(top: Double = 0, left: Double = 0, bottom: Double = 0, right: Double = 0) {
        self.top = top
        self.left = left
        self.bottom = bottom
        self.right = right
    }

    /// Points from the middle of the map right and down to the place it looks at.
    public var middleOffset: CGVector { CGVector(dx: (left - right) / 2, dy: (top - bottom) / 2) }

    /// Whether a map of this size is still seen between its edges.
    public func leavesMap(width: Double, height: Double) -> Bool {
        width > left + right && height > top + bottom
    }

    /// Whether this covers more of any edge than `other`.
    public func reachesBeyond(_ other: MapCover) -> Bool {
        top > other.top || left > other.left || bottom > other.bottom || right > other.right
    }

    /// The cover on the way from this one to `other`, where 1 is there.
    public func moved(to other: MapCover, by part: Double) -> MapCover {
        func between(_ from: Double, _ to: Double) -> Double { from + (to - from) * part }
        return MapCover(
            top: between(top, other.top), left: between(left, other.left), bottom: between(bottom, other.bottom),
            right: between(right, other.right)
        )
    }
}

/// A map with what lies over its edges, in points.
public struct MapOpening: Equatable, Sendable {
    public var width: Double
    public var height: Double
    public var cover: MapCover

    public init(width: Double, height: Double, cover: MapCover = MapCover()) {
        self.width = width
        self.height = height
        self.cover = cover
    }

    /// Whether a map that was drawn for `other` can now have a place under an edge.
    public func showsLess(than other: MapOpening) -> Bool {
        width != other.width || height != other.height || cover.reachesBeyond(other.cover)
    }
}

/// What the pilot has changed since the map last showed a change.
struct UnshownRouteEdit {
    enum Change {
        /// Points of a route. `isBeforeShown` says that the route before stays on the map beside the new
        /// one, as with a clearance that is not accepted yet.
        case route(PlanSlotId, before: [FlightPlanWaypoint], after: [FlightPlanWaypoint], isBeforeShown: Bool)
        /// Another plan was opened or brought in.
        case opened([FlightPlanWaypoint])
        /// The aircraft leaves its route for a place.
        case wayToFly(from: MapPlace?, to: MapPlace)
    }

    let change: Change
}

extension FlightDeckController {
    /// The routes a pilot can edit, as they are now.
    var editableRoutes: [PlanSlotId: [FlightPlanWaypoint]] {
        var routes = Dictionary(uniqueKeysWithValues: PlanSlotId.allCases.map { ($0, waypoints(for: $0)) })
        routes[.active] = flightPlanWaypoints
        return routes
    }

    /// Keeps what changed since `before` for the map. An action that changes several routes, such as
    /// flying the standby one, is about the active route.
    func noteRouteEdit(since before: [PlanSlotId: [FlightPlanWaypoint]]) {
        let after = editableRoutes
        // Every slot is read from its route text again, so a point can be a new one at the same place.
        for slot in PlanSlotId.allCases {
            let (old, new) = (before[slot] ?? [], after[slot] ?? [])
            guard old != new, !FlightPlanRustBridge.focus(before: old, after: new, isBeforeShown: false).isEmpty
            else { continue }
            return noteRouteEdit(in: slot, before: old, after: new)
        }
    }

    /// Keeps an edit for the map. Edits of one route that follow each other before the map shows them,
    /// as when a route is typed, count as one.
    func noteRouteEdit(in slot: PlanSlotId, before: [FlightPlanWaypoint], after: [FlightPlanWaypoint]) {
        let change: UnshownRouteEdit.Change
        switch unshownRouteEdit?.change {
        case let .route(earlier, first, _, isBeforeShown) where earlier == slot:
            change = .route(slot, before: first, after: after, isBeforeShown: isBeforeShown)
        case .opened where slot == .active:
            change = .opened(after)
        default:
            // The standby route is a proposal for the active one, and both are drawn.
            change = slot == .standby
                ? .route(slot, before: flightPlanWaypoints, after: after, isBeforeShown: true)
                : .route(slot, before: before, after: after, isBeforeShown: false)
        }
        note(change)
    }

    /// Keeps for the map that the active route is another one, not an edit of the one it shows.
    func noteOpenedRoute() {
        guard !flightPlanWaypoints.isEmpty else { return }
        note(.opened(flightPlanWaypoints))
    }

    /// Keeps for the map that the aircraft now flies to `target` from where it is.
    func noteWayToFly(to target: MapPlace) {
        note(.wayToFly(from: presentPositionWaypoint().map(MapPlace.init), to: target))
    }

    private func note(_ change: UnshownRouteEdit.Change) {
        unshownRouteEdit = UnshownRouteEdit(change: change)
        routeEditRevision &+= 1
    }

    /// The places that the pilot's edits since the last call are about, none when no point moved.
    public func takeRouteEditPlaces() -> [MapPlace] {
        guard let edit = unshownRouteEdit else { return [] }
        unshownRouteEdit = nil
        return switch edit.change {
        case let .route(_, before, after, isBeforeShown):
            FlightPlanRustBridge.focus(before: before, after: after, isBeforeShown: isBeforeShown)
        case let .opened(route):
            route.map(MapPlace.init)
        case let .wayToFly(from, to):
            [from, to].compactMap(\.self)
        }
    }

    /// The places of `takeRouteEditPlaces()`, once `cover` leaves anything to be seen of a map of this size.
    /// Until then the edits wait, and those that follow count as one with them.
    public func takeRouteEditPlaces(under cover: MapCover, width: Double, height: Double) -> [MapPlace] {
        cover.leavesMap(width: width, height: height) ? takeRouteEditPlaces() : []
    }

    /// The places of the procedure that the pilot is choosing. A departure or arrival comes with its
    /// airport, which is not one of its points.
    public var procedurePreviewPlaces: [MapPlace] {
        guard let procedurePreview else { return [] }
        let procedure = procedurePreview.procedure
        let airport = procedure.kind == .approach ? nil : airportPosition(of: procedure.airportIdent)
        return procedurePreview.waypoints.map(MapPlace.init)
            + [airport.map { MapPlace(latitudeDeg: $0.latitudeDeg, longitudeDeg: $0.longitudeDeg) }].compactMap(\.self)
    }
}

/// The map as a view is chosen for it: its size, what covers it, and where it looks.
struct PlacesFraming: Encodable {
    let places: [[Double]]
    let widthPoints: Double
    let heightPoints: Double
    let coveredTopPoints: Double
    let coveredBottomPoints: Double
    let coveredLeftPoints: Double
    let coveredRightPoints: Double
    let now: MapPose?
}

extension FlightPlanRustBridge {
    private struct WirePoint: Codable {
        let latitudeDeg: Double
        let longitudeDeg: Double
        let procedureRoleTag: String
        let isMissedApproach: Bool

        init(_ point: FlightPlanWaypoint) {
            latitudeDeg = point.latitudeDeg
            longitudeDeg = point.longitudeDeg
            procedureRoleTag = point.procedureRoleTag
            isMissedApproach = point.isMissedApproach
        }
    }

    private struct WireEdit: Encodable {
        let before: [WirePoint]
        let after: [WirePoint]
        let isBeforeShown: Bool
    }

    static func focus(
        before: [FlightPlanWaypoint], after: [FlightPlanWaypoint], isBeforeShown: Bool
    ) -> [MapPlace] {
        let edit = WireEdit(
            before: before.map(WirePoint.init), after: after.map(WirePoint.init), isBeforeShown: isBeforeShown
        )
        let points: Result<[WirePoint], NavigationToolError> = call(edit, flightdeck_route_edit_focus_json)
        return ((try? points.get()) ?? []).map {
            MapPlace(latitudeDeg: $0.latitudeDeg, longitudeDeg: $0.longitudeDeg)
        }
    }

    /// The view, flat and north up, that shows all `places` in the part of the map that `cover` leaves free.
    /// Nil without places, and when the map shows them well enough from `now`.
    public static func mapView(
        showing places: [MapPlace], width: Double, height: Double, cover: MapCover = MapCover(), now: MapPose? = nil
    ) -> MapViewpoint? {
        let framing = PlacesFraming(
            places: places.map { [$0.latitudeDeg, $0.longitudeDeg] }, widthPoints: width, heightPoints: height,
            coveredTopPoints: cover.top, coveredBottomPoints: cover.bottom,
            coveredLeftPoints: cover.left, coveredRightPoints: cover.right, now: now
        )
        let view: Result<MapViewpoint, NavigationToolError> = call(framing, flightdeck_frame_places_json)
        return try? view.get()
    }

    /// The view that keeps `places` in sight when `opening` takes the place of `before`, because something
    /// comes to lie over the map or the phone is folded. Nil when the map did not show them well from `now`,
    /// because the pilot looks at something else, and when it still does.
    public static func mapView(
        keeping places: [MapPlace], in opening: MapOpening, before: MapOpening, now: MapPose
    ) -> MapViewpoint? {
        func view(in opening: MapOpening) -> MapViewpoint? {
            mapView(showing: places, width: opening.width, height: opening.height, cover: opening.cover, now: now)
        }
        return view(in: before) == nil ? view(in: opening) : nil
    }
}
