@testable import FlightDeckKit
import Foundation
import Testing

/// The map goes to what an edit is about, and to nothing that the pilot did not edit.
@MainActor
@Suite("Route edits on the map")
struct RouteEditOnMapTests {
    private final class Plan {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let controller: FlightDeckController

        @MainActor
        init(_ route: [FlightPlanWaypoint] = []) {
            controller = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: directory.path)
            if !route.isEmpty { controller.applyFlightPlanAction(.setWaypoints(route)) }
            _ = controller.takeRouteEditPlaces()
        }

        deinit { try? FileManager.default.removeItem(at: directory) }
    }

    /// Points on one parallel, so that a point is known by its longitude.
    private func point(_ longitudeDeg: Double) -> FlightPlanWaypoint {
        FlightPlanWaypoint(
            ident: "P\(Int(-longitudeDeg))", kind: .coordinate, name: "", latitudeDeg: 40, longitudeDeg: longitudeDeg
        )
    }

    private func longitudes(shownBy controller: FlightDeckController) -> [Double] {
        controller.takeRouteEditPlaces().map(\.longitudeDeg)
    }

    @Test("A point put into a route is shown between its neighbours, once")
    func insertedPoint() {
        let plan = Plan([-90, -80, -70, -60].map(point))
        let before = plan.controller.routeEditRevision
        plan.controller.applyFlightPlanAction(.insertWaypointAtIndex(point(-75), index: 2))
        #expect(plan.controller.routeEditRevision != before)
        #expect(longitudes(shownBy: plan.controller) == [-80, -75, -70])
        #expect(longitudes(shownBy: plan.controller).isEmpty)
    }

    @Test("An edit made while nothing of the map is seen is shown once some of it is")
    func editUnderCover() {
        let plan = Plan([-90, -80, -70, -60].map(point))
        func shown(under cover: MapCover) -> [Double] {
            plan.controller.takeRouteEditPlaces(under: cover, width: 951, height: 669).map(\.longitudeDeg)
        }
        plan.controller.applyFlightPlanAction(.insertWaypointAtIndex(point(-75), index: 2))
        #expect(shown(under: MapCover(top: 120, bottom: 620)).isEmpty)
        #expect(shown(under: MapCover(left: 951)).isEmpty)
        #expect(shown(under: MapCover(top: 120, left: 400, bottom: 220)) == [-80, -75, -70])
        #expect(shown(under: MapCover()).isEmpty)
    }

    @Test("Undoing an edit shows the same part of the route again")
    func undoneEdit() {
        let plan = Plan([-90, -80, -70, -60].map(point))
        plan.controller.applyFlightPlanAction(.insertWaypointAtIndex(point(-75), index: 2))
        _ = plan.controller.takeRouteEditPlaces()
        #expect(plan.controller.undoFlightPlanEdit())
        let shown = longitudes(shownBy: plan.controller)
        #expect(shown.min() == -80)
        #expect(shown.max() == -70)
    }

    @Test("Edits that follow each other count as one until the map shows them")
    func burst() {
        let plan = Plan([-90, -80, -70, -60].map(point))
        plan.controller.applyFlightPlanAction(.insertWaypointAtIndex(point(-85), index: 1))
        plan.controller.applyFlightPlanAction(.insertWaypointAtIndex(point(-65), index: 4))
        let shown = longitudes(shownBy: plan.controller)
        #expect(shown.min() == -90)
        #expect(shown.max() == -60)
    }

    @Test("A new destination shows the whole route")
    func newDestination() {
        let plan = Plan([-90, -80, -70].map(point))
        plan.controller.applyFlightPlanAction(.appendWaypoint(point(-60)))
        #expect(longitudes(shownBy: plan.controller) == [-90, -80, -70, -60])
    }

    @Test("Changing no position leaves the map alone")
    func nothingMoved() throws {
        let plan = Plan([-90, -80, -70].map(point))
        let middle = plan.controller.flightPlanWaypoints[1]
        plan.controller.applyFlightPlanAction(.updateWaypointMetadata(
            id: middle.id, altitudeConstraint: .at(feet: 9_000), turnType: middle.turnType,
            turnDirection: middle.turnDirection
        ))
        #expect(plan.controller.takeRouteEditPlaces().isEmpty)
        plan.controller.applyFlightPlanAction(.reverseRoute)
        #expect(plan.controller.takeRouteEditPlaces().isEmpty)
    }

    @Test("Direct to a point shows the aircraft and the point")
    func directTo() {
        let plan = Plan([-90, -80, -70, -60].map(point))
        plan.controller.applyFlightPlanAction(.directTo(plan.controller.flightPlanWaypoints[2], ownshipPosition: point(-87)))
        #expect(longitudes(shownBy: plan.controller).last == -70)
    }

    @Test("Opening another plan shows all of it, not the part that differs")
    func openedPlan() throws {
        let plan = Plan([-90, -80, -70].map(point))
        let first = try #require(plan.controller.activeFlightPlanRecord)
        plan.controller.startNewFlightPlan()
        plan.controller.applyFlightPlanAction(.setWaypoints([-90, -80, -60].map(point)))
        _ = plan.controller.takeRouteEditPlaces()
        plan.controller.activateFlightPlanRecord(id: first.id)
        #expect(longitudes(shownBy: plan.controller) == [-90, -80, -70])
    }

    @Test("A proposed route is shown from where it leaves the active one to where it is back on it")
    func proposedRoute() throws {
        let plan = Plan()
        plan.controller.setFlightPlanCodes(["KDCA", "KORF"])
        let ends = plan.controller.flightPlanWaypoints
        let departure = try #require(ends.first), destination = try #require(ends.last)
        // Route text gives a picked point to the minute, so the standby route has the first one elsewhere.
        plan.controller.applyFlightPlanAction(
            .setWaypoints([departure, point(-80.002), point(-70), point(-60), destination])
        )
        _ = plan.controller.takeRouteEditPlaces()
        var proposed = plan.controller.flightPlanWaypoints
        proposed[2] = point(-72)
        plan.controller.applyFlightPlanAction(.setWaypoints(proposed), to: .standby)
        #expect(Set(longitudes(shownBy: plan.controller).map { $0.rounded() }) == [-80, -72, -70, -60])
    }

    @Test("A procedure being chosen is shown with its airport and its missed approach")
    func chosenProcedure() throws {
        let controller = Plan().controller
        let airport = try #require(controller.airportPosition(of: "KJAC"))
        func places(_ kind: CifpProcedureKind) throws -> (shown: [MapPlace], preview: ProcedurePreviewState) {
            let procedure = try #require(controller.availableCifpProcedures(forAirport: "KJAC", kind: kind).first)
            controller.setProcedurePreview(
                procedure, runwayTransitionIdent: procedure.runwayTransitions.first?.ident,
                enrouteOrFeederTransitionIdent: procedure.enrouteOrFeederTransitions.first?.ident,
                includeMissedApproach: true
            )
            return (controller.procedurePreviewPlaces, try #require(controller.procedurePreview))
        }
        let departure = try places(.sid)
        #expect(departure.shown == departure.preview.waypoints.map(MapPlace.init)
            + [MapPlace(latitudeDeg: airport.latitudeDeg, longitudeDeg: airport.longitudeDeg)])
        let approach = try places(.approach)
        #expect(!approach.preview.missedWaypoints.isEmpty)
        #expect(approach.shown == approach.preview.waypoints.map(MapPlace.init))

        controller.setProcedurePreview(nil)
        #expect(controller.procedurePreviewPlaces.isEmpty)
    }

    @Test("Places are framed between what covers the map, and not at all when they are in view")
    func framing() throws {
        let places = [39.0, 41.0].map { MapPlace(latitudeDeg: $0, longitudeDeg: -74) }
        let free = try #require(FlightPlanRustBridge.mapView(showing: places, width: 1000, height: 800))
        let aboveSheet = try #require(
            FlightPlanRustBridge.mapView(showing: places, width: 1000, height: 800, cover: MapCover(bottom: 400))
        )
        let belowControls = try #require(
            FlightPlanRustBridge.mapView(showing: places, width: 1000, height: 800, cover: MapCover(top: 400))
        )
        #expect(abs(free.longitudeDeg + 74) < 1e-6)
        // The map has its middle in the free part, so it looks at the same place. Half the height takes one
        // zoom less.
        #expect(abs(aboveSheet.latitudeDeg - free.latitudeDeg) < 0.05)
        #expect(abs(free.zoom - aboveSheet.zoom - 1) < 0.05)
        #expect(belowControls == aboveSheet)
        func abreast(under cover: MapCover) throws -> MapViewpoint {
            let places = [-77.0, -71.0].map { MapPlace(latitudeDeg: 40, longitudeDeg: $0) }
            return try #require(FlightPlanRustBridge.mapView(showing: places, width: 1000, height: 800, cover: cover))
        }
        // Beside a panel at either side half the width is left.
        let besidePanel = try abreast(under: MapCover(left: 500))
        #expect(try abs(abreast(under: MapCover()).zoom - besidePanel.zoom - 1) < 0.05)
        #expect(try abreast(under: MapCover(right: 500)) == besidePanel)

        func pose(leaning pitchDeg: Double, zoomedOut zooms: Double = 0) -> MapPose {
            MapPose(
                latitudeDeg: free.latitudeDeg, longitudeDeg: free.longitudeDeg, zoom: free.zoom - zooms,
                bearingDeg: 0, pitchDeg: pitchDeg
            )
        }
        #expect(FlightPlanRustBridge.mapView(showing: places, width: 1000, height: 800, now: pose(leaning: 0)) == nil)
        #expect(FlightPlanRustBridge.mapView(showing: [], width: 1000, height: 800) == nil)

        // A keyboard comes up under the plan.
        func keeping(_ places: [MapPlace], from now: MapPose) -> MapViewpoint? {
            FlightPlanRustBridge.mapView(
                keeping: places, in: MapOpening(width: 1000, height: 800, cover: MapCover(bottom: 400)),
                before: MapOpening(width: 1000, height: 800), now: now
            )
        }
        #expect(keeping(places, from: pose(leaning: 0)) == aboveSheet)
        // The pilot looks at another part of the world, or at much more of it than the route.
        let elsewhere = MapPose(latitudeDeg: 10, longitudeDeg: 20, zoom: free.zoom, bearingDeg: 0, pitchDeg: 0)
        #expect(keeping(places, from: elsewhere) == nil)
        #expect(keeping(places, from: pose(leaning: 0, zoomedOut: 3)) == nil)
        #expect(keeping([], from: pose(leaning: 0)) == nil)
    }

    /// A phone that is folded: the plan stands beside the map before, and under it afterwards.
    @Test func placesStayInSightWhenTheWindowChanges() throws {
        let places = [MapPlace(latitudeDeg: 40.69, longitudeDeg: -74.17), MapPlace(latitudeDeg: 42.36, longitudeDeg: -71.01)]
        let unfolded = MapOpening(width: 951, height: 669, cover: MapCover(top: 110, left: 408, bottom: 34, right: 72))
        let folded = MapOpening(width: 452, height: 658, cover: MapCover(top: 110, bottom: 430))
        #expect(folded.showsLess(than: unfolded))
        #expect(unfolded.showsLess(than: folded))
        #expect(!folded.showsLess(than: folded))

        func view(in opening: MapOpening) throws -> MapPose {
            let view = try #require(FlightPlanRustBridge.mapView(
                showing: places, width: opening.width, height: opening.height, cover: opening.cover
            ))
            return MapPose(
                latitudeDeg: view.latitudeDeg, longitudeDeg: view.longitudeDeg, zoom: view.zoom, bearingDeg: 0, pitchDeg: 0
            )
        }
        let now = try view(in: unfolded)
        let after = try #require(FlightPlanRustBridge.mapView(keeping: places, in: folded, before: unfolded, now: now))
        #expect(after.zoom < now.zoom)
        #expect(try after.zoom == view(in: folded).zoom)
        // Unfolded again there is more room, and the route is still well in sight.
        #expect(try FlightPlanRustBridge.mapView(
            keeping: places, in: unfolded, before: folded, now: view(in: folded)
        ) == nil)
    }
}
