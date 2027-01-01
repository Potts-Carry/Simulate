import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Coordinate formats, crossing on a bearing, and time on target")
struct NavigationToolsTests {
    private func makeController() throws -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("nav-tools-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return (FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: dir.path), dir)
    }

    private let newark = FlightPlanWaypoint(
        ident: "KEWR", kind: .airport, name: "Newark", latitudeDeg: 40.6925, longitudeDeg: -74.1687
    )
    private let teterboro = FlightPlanWaypoint(
        ident: "KTEB", kind: .airport, name: "Teterboro", latitudeDeg: 40.8501, longitudeDeg: -74.0608
    )
    /// Its position is not a whole minute, as the ICAO route text writes it.
    private let picked = FlightPlanWaypoint(
        ident: "40.76N/74.12W", kind: .coordinate, name: "Picked point", latitudeDeg: 40.7571, longitudeDeg: -74.1212
    )

    private func ownship(_ latDeg: Double, _ lonDeg: Double, speedKt: Double) -> OwnshipSnapshot {
        OwnshipSnapshot(
            gnssValid: true,
            groundVectorValid: true,
            latitudeDeg: latDeg,
            longitudeDeg: lonDeg,
            groundSpeedKt: speedKt
        )
    }

    private func crossing(
        of target: FlightPlanWaypoint,
        in ctrl: FlightDeckController,
        legLengthNm: Double = 1,
        isDirectTo: Bool = false
    ) -> CrossPointEdit {
        ctrl.crossPointEdit(
            target: target,
            inboundId: UUID(),
            bearingDeg: 31,
            reference: .true,
            legLengthNm: legLengthNm,
            isDirectTo: isDirectTo
        )
    }

    private func metres(_ a: FlightPlanWaypoint, _ b: FlightPlanWaypoint) -> Double {
        RouteLegMetrics.between(
            lat1Deg: a.latitudeDeg, lon1Deg: a.longitudeDeg,
            lat2Deg: b.latitudeDeg, lon2Deg: b.longitudeDeg,
            radiusMeters: 6_371_000
        ).distanceMeters
    }

    @Test("A position is offered in six formats on the Earth and three elsewhere")
    func coordinateFormats() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let options = ctrl.coordinateOptions(latDeg: 40.422957, lonDeg: -105.519251)
        #expect(options.map(\.title) == [
            "DD.dd°", "DD°MM.mm", "DD°MM'SS\"", "MGRS, 6-digit", "MGRS, 8-digit", "MGRS, 10-digit",
        ])
        #expect(options.first(where: \.isDefault)?.value == "40°25.38'N/105°31.16'W")
        #expect(options.last?.value == "13TDE5595174832")
        #expect(FlightPlanRustBridge.coordinateOptions(latDeg: 1, lonDeg: 2, isEarth: false).count == 3)
        #expect(ctrl.coordinateOptions(latDeg: .nan, lonDeg: 0).isEmpty)
    }

    @Test("A copied position can be pasted back in every format")
    func coordinatesReadBack() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        for option in ctrl.coordinateOptions(latDeg: 40.422957, lonDeg: -105.519251) {
            let pasted = try #require(RouteAsciiInput.normalized(option.value))
            let point = try #require(RouteAsciiInput.parseCoordinate(pasted, isEarth: true), "\(option.value)")
            #expect(abs(point.latitudeDeg - 40.422957) < 0.006, "\(option.value)")
            #expect(abs(point.longitudeDeg + 105.519251) < 0.006, "\(option.value)")
            #expect(ctrl.resolveNavigationIdentifier(option.value)?.kind == .coordinate, "\(option.value)")
        }
        #expect(RouteAsciiInput.parseCoordinate("13TDE559748", isEarth: false) == nil)
    }

    @Test("A round trip is crossed and timed where it arrives, also before takeoff")
    func roundTrip() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let home = FlightPlanWaypoint(
            ident: "KEWR", kind: .airport, name: "Newark", latitudeDeg: 40.6925, longitudeDeg: -74.1687
        )
        ctrl.applyFlightPlanAction(.setWaypoints([newark, teterboro, home], preferredActiveIndex: 1))
        let arrival = try #require(ctrl.flightPlanWaypoints.last)
        let onMap = NavigationPoint(
            key: "apt:KEWR", identifier: "KEWR", kind: .airport, name: "Newark", region: "",
            latitudeDeg: 40.6925, longitudeDeg: -74.1687
        )
        #expect(ctrl.routeVisit(to: onMap)?.id == arrival.id)

        // The map names the visit, and another client may only know the place.
        for target in [try #require(ctrl.routeVisit(to: onMap)), FlightPlanWaypoint(point: onMap)] {
            #expect(ctrl.addCrossing(crossing(of: target, in: ctrl)))
            #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["KEWR", "KTEB", "KEWR-IN031T-1", "KEWR"])
            #expect(ctrl.undoFlightPlanEdit())
        }
    }

    @Test("A one mile inbound leg survives undo, redo and loading the plan again")
    func crossingSurvivesTheRouteText() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.applyFlightPlanAction(.setWaypoints([newark, picked, teterboro], preferredActiveIndex: 1))
        let before = ctrl.flightPlanWaypoints

        #expect(ctrl.addCrossing(crossing(of: before[1], in: ctrl)))
        let crossed = ctrl.flightPlanWaypoints
        #expect(crossed.map(\.ident) == ["KEWR", "PT-IN031T-1", "40.76N/74.12W", "KTEB"])
        #expect(abs(metres(crossed[1], crossed[2]) - 1_852) < 1)

        #expect(ctrl.undoFlightPlanEdit())
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == before.map(\.ident))
        #expect(ctrl.redoFlightPlanEdit())
        let record = try #require(ctrl.authoritativePlanRecord)
        let loaded = ctrl.compileFlightPlan(record: record).active.waypoints
        for restored in [ctrl.flightPlanWaypoints, loaded] {
            #expect(restored.count == crossed.count)
            for (was, now) in zip(crossed, restored) where was.kind == .coordinate {
                #expect(was.ident == now.ident)
                #expect(was.name == now.name)
                #expect(metres(was, now) < 0.1)
            }
        }
    }

    @Test("Undoing a direct leg to an inbound point takes the point out of the route")
    func undoTakesBackDirectTo() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.applyFlightPlanAction(.setWaypoints([newark, picked, teterboro], preferredActiveIndex: 2))
        let target = ctrl.flightPlanWaypoints[2]
        var edit = crossing(of: target, in: ctrl, legLengthNm: 5, isDirectTo: true)
        edit.ownshipPosition = FlightPlanWaypoint(
            ident: "PPOS", kind: .coordinate, name: "Present position", latitudeDeg: 40.7, longitudeDeg: -74.3
        )
        #expect(ctrl.addCrossing(edit))
        #expect(ctrl.flightPlanState.activeWaypoint?.ident == "KTEB-IN031T-5")
        #expect(ctrl.flightPlanState.directToOrigin != nil)

        #expect(ctrl.undoFlightPlanEdit())
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["KEWR", "40.76N/74.12W", "KTEB"])
        #expect(ctrl.flightPlanState.activeWaypoint?.ident == "KTEB")
        #expect(ctrl.flightPlanState.directToOrigin == nil)
    }

    @Test("The leg being set up is on the map until it is added")
    func crossingPreview() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.applyFlightPlanAction(.setWaypoints([newark, teterboro]))
        let edit = crossing(of: picked, in: ctrl, legLengthNm: 5)
        let revision = ctrl.routeOverlayRevision
        #expect(try ctrl.previewCrossing(edit).get().ident == "PT-IN031T-5")
        #expect(ctrl.routeOverlayRevision != revision)
        #expect(ctrl.flightPlanGeoJson().contains("preview_leg"))
        #expect(ctrl.addCrossing(edit))
        #expect(!ctrl.flightPlanGeoJson().contains("preview_leg"))
        #expect(ctrl.flightPlanWaypoints.count == 4)

        var refused = edit
        refused.bearingDeg = 400
        guard case let .failure(error) = ctrl.previewCrossing(refused) else {
            Issue.record("A bearing of 400° was accepted")
            return
        }
        #expect(!error.message.isEmpty)
        #expect(ctrl.crossingPreview == nil)
    }

    @Test("A point is put below the middle of the map by looking north of it")
    func pointIsFramedBelowTheMiddle() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        func view(legNm: Double) -> MapViewpoint? {
            ctrl.mapView(
                of: newark, legNm: legNm, legPoints: 100, rightPoints: 0, downPoints: 150, mapBearingDeg: 0
            )
        }
        let near = try #require(view(legNm: 1))
        let far = try #require(view(legNm: 10))
        #expect(near.latitudeDeg > newark.latitudeDeg)
        #expect(abs(near.longitudeDeg - newark.longitudeDeg) < 1e-6)
        #expect(near.zoom > far.zoom)
        #expect(view(legNm: 0) == nil)
    }

    @Test("A crossing of the departure is refused, and its leg stays on the map to be changed")
    func crossingOfTheDepartureIsRefused() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.applyFlightPlanAction(.setWaypoints([newark, teterboro]))
        let edit = crossing(of: ctrl.flightPlanWaypoints[0], in: ctrl, legLengthNm: 5)
        _ = try ctrl.previewCrossing(edit).get()
        #expect(!ctrl.addCrossing(edit))
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["KEWR", "KTEB"])
        #expect(ctrl.crossingPreview != nil)
        ctrl.endCrossingPreview()
        #expect(ctrl.crossingPreview == nil)
    }

    @Test("A time on target is saved with the plan and can be undone")
    func timeOnTargetIsSaved() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let back = FlightPlanWaypoint(
            ident: "KEWR", kind: .airport, name: "Newark", latitudeDeg: 40.6925, longitudeDeg: -74.1687
        )
        ctrl.applyFlightPlanAction(.setWaypoints([newark, picked, back], preferredActiveIndex: 1))
        #expect(ctrl.setTimeOnTarget(waypointId: ctrl.flightPlanWaypoints[2].id, utcS: 1_798_000_000))
        #expect(ctrl.timeOnTarget.points.map(\.clock) == ["04:26:40Z"])
        let record = try #require(ctrl.authoritativePlanRecord)
        let saved = try JSONDecoder().decode(FlightPlanRecord.self, from: JSONEncoder().encode(record))
        let loaded = ctrl.compileFlightPlan(record: saved).active.waypoints
        #expect(loaded.map(\.totUtcS) == [nil, nil, 1_798_000_000])
        #expect(ctrl.flightPlanGeoJson().contains("TOT 04:26:40Z"))
        #expect(ctrl.undoFlightPlanEdit())
        #expect(ctrl.flightPlanWaypoints.allSatisfy { $0.totUtcS == nil })
        #expect(ctrl.timeOnTarget == .none)
    }

    @Test("A timed point is crossed once, abeam, and shown for five seconds")
    func crossingATimedPoint() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let north = { (ident: String, latDeg: Double) in
            FlightPlanWaypoint(ident: ident, kind: .fix, name: ident, latitudeDeg: latDeg, longitudeDeg: -74)
        }
        let start = 1_798_000_000.0
        ctrl.applyFlightPlanAction(.setWaypoints(
            [north("AAAAA", 40), north("BBBBB", 40.5), north("CCCCC", 41)], preferredActiveIndex: 1
        ))
        ctrl.setTimeOnTarget(waypointId: ctrl.flightPlanWaypoints[1].id, utcS: Int64(start) + 4)
        ctrl.setTimeOnTarget(waypointId: ctrl.flightPlanWaypoints[2].id, utcS: Int64(start) + 900)
        #expect(ctrl.activeWaypointIndex == 1)

        // Half a mile short, where the turn to the next leg would begin.
        let short = ownship(40.5 - 0.5 / 60, -74, speedKt: 120)
        ctrl.advanceWaypointSequencingIfNeeded(ownship: short, nowUtcS: start)
        #expect(ctrl.activeWaypointIndex == 1)

        // A thirtieth of a mile beyond is one second at 120 knots.
        let beyond = ownship(40.5 + (1.0 / 30) / 60, -74, speedKt: 120)
        ctrl.advanceWaypointSequencingIfNeeded(ownship: beyond, nowUtcS: start + 2)
        #expect(ctrl.activeWaypointIndex == 2)
        #expect(abs((ctrl.totCrossing?.crossedUtcS ?? 0) - (start + 1)) < 0.1)

        ctrl.refreshTimeOnTarget(ownship: beyond, nowUtcS: start + 3, isForced: true)
        #expect(ctrl.timeOnTarget.guidance?.phase == .fixCrossed)
        #expect(ctrl.timeOnTarget.guidance?.words.speedValue == "BBBBB")
        ctrl.refreshTimeOnTarget(ownship: beyond, nowUtcS: start + 7, isForced: true)
        #expect(ctrl.timeOnTarget.guidance?.ident == "CCCCC")
        #expect(ctrl.timeOnTarget.guidance?.phase == .onSpeed)
        #expect(ctrl.timeOnTarget.point(for: ctrl.flightPlanWaypoints[2].id)?.clock == "04:41:40Z")

        // The last point stays active; the crossing is not dated again.
        let end = ownship(41 + (1.0 / 30) / 60, -74, speedKt: 120)
        ctrl.advanceWaypointSequencingIfNeeded(ownship: end, nowUtcS: start + 901)
        let crossed = ctrl.totCrossing
        #expect(crossed?.ident == "CCCCC")
        ctrl.advanceWaypointSequencingIfNeeded(ownship: end, nowUtcS: start + 903)
        #expect(ctrl.totCrossing == crossed)
        ctrl.refreshTimeOnTarget(ownship: end, nowUtcS: start + 910, isForced: true)
        #expect(ctrl.timeOnTarget.guidance == nil)
    }

    @Test("The only point of a route is crossed once too")
    func crossingTheOnlyPoint() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let start = 1_798_000_000.0
        ctrl.applyFlightPlanAction(.setWaypoints(
            [FlightPlanWaypoint(ident: "AAAAA", kind: .fix, name: "", latitudeDeg: 40, longitudeDeg: -74)],
            preferredActiveIndex: 0
        ))
        ctrl.setTimeOnTarget(waypointId: try #require(ctrl.flightPlanWaypoints.first).id, utcS: Int64(start))

        ctrl.advanceWaypointSequencingIfNeeded(ownship: ownship(39.9, -74, speedKt: 120), nowUtcS: start - 180)
        #expect(ctrl.totCrossing == nil)
        let over = ownship(40, -74, speedKt: 120)
        ctrl.advanceWaypointSequencingIfNeeded(ownship: over, nowUtcS: start + 1)
        #expect(ctrl.totCrossing?.ident == "AAAAA")
        #expect(ctrl.totCrossing?.crossedUtcS == start + 1)
        #expect(ctrl.activeWaypointIndex == 0)
        ctrl.refreshTimeOnTarget(ownship: over, nowUtcS: start + 2, isForced: true)
        #expect(ctrl.timeOnTarget.guidance?.phase == .fixCrossed)

        // Still beside the point a second later, which is no second crossing.
        ctrl.advanceWaypointSequencingIfNeeded(ownship: over, nowUtcS: start + 2)
        #expect(ctrl.totCrossing?.crossedUtcS == start + 1)
    }

    @Test("A recorded track gives no guidance, because it replays another time")
    func replayGivesNoGuidance() throws {
        let (controller, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let target = try #require(controller.flightPlanWaypoints.last)
        controller.setTimeOnTarget(waypointId: target.id, utcS: Int64(Date().timeIntervalSince1970) + 1_800)
        #expect(controller.timeOnTarget.guidance != nil)
        let kml = """
        <kml><Placemark><LineString><altitudeMode>absolute</altitudeMode>
        <coordinates>-74,40.77,300 -74,40.78,300</coordinates></LineString></Placemark></kml>
        """
        try #require(controller.loadKmlData(Data(kml.utf8)))
        controller.refreshTimeOnTarget(ownship: controller.latestFrame?.ownship, isForced: true)
        #expect(controller.isPreviewingTrack)
        #expect(controller.timeOnTarget.guidance == nil)
    }

    @Test("A time of day is read on the pilot's clock and falls on the next day after midnight")
    func timeEntry() throws {
        let evening: Int64 = 86_400 * 20_000 + 23 * 3_600
        #expect(try FlightPlanRustBridge.parseTimeOnTarget("00:10", utcOffsetS: 0, notBeforeUtcS: evening).get()
            == 86_400 * 20_001 + 600)
        #expect(try FlightPlanRustBridge.parseTimeOnTarget("19:30:15", utcOffsetS: -4 * 3_600, notBeforeUtcS: evening).get()
            == 86_400 * 20_000 + 23 * 3_600 + 1_815)
        guard case let .failure(error) = FlightPlanRustBridge.parseTimeOnTarget("25:00", utcOffsetS: 0, notBeforeUtcS: evening) else {
            Issue.record("25:00 was accepted")
            return
        }
        #expect(!error.message.isEmpty)
        #expect(FlightPlanRustBridge.clock(utcS: evening) == "23:00:00Z")

        // New York sets its clocks forward at 07:00Z on 8 March 2026.
        let newYork = try #require(TimeZone(identifier: "America/New_York"))
        let before = Date(timeIntervalSince1970: 1_772_949_600)
        let after = try FlightDeckController.timeOnTarget(from: "08:00", isLocal: true, now: before, timeZone: newYork).get()
        #expect(FlightPlanRustBridge.clock(utcS: after) == "12:00:00Z")
        #expect(FlightDeckController.clock(utcS: after, isLocal: true, timeZone: newYork) == "08:00:00")

        // With a Z it is Zulu, whatever clock is selected.
        let zulu = try FlightDeckController.timeOnTarget(from: "12:00Z", isLocal: true, now: before, timeZone: newYork).get()
        #expect(zulu == after)
    }

    @Test("A sync with the panel keeps the time and the name of a point")
    func panelSyncKeepsTheTime() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        var named = picked
        named.ident = "KTEB-IN031T-5"
        named.totUtcS = 1_798_000_000
        var fromPanel = FlightPlanWaypoint(
            ident: "4045.4N07407.3W", kind: .coordinate, name: "",
            latitudeDeg: picked.latitudeDeg + 0.000_01, longitudeDeg: picked.longitudeDeg
        )
        ctrl.restoreLocalIdentity(of: &fromPanel, from: [newark, named])
        #expect(fromPanel.ident == "KTEB-IN031T-5")
        #expect(fromPanel.totUtcS == 1_798_000_000)
        var elsewhere = teterboro
        ctrl.restoreLocalIdentity(of: &elsewhere, from: [newark, named])
        #expect(elsewhere == teterboro)
    }
}
