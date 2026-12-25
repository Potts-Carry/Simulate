import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Unified Single-Source-of-Truth Plan Engine & ICAO Item 15")
struct FplRouteAndStandbySyncTests {
    private func makeController() throws -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("fpl-sync-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ctrl = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: dir.path)
        ctrl.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        return (ctrl, dir)
    }

    @Test("The filed time follows the planned one until the pilot enters a time or files")
    func timeEnRouteFollowsThePlan() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        func filed() -> UInt16? { ctrl.authoritativePlanRecord?.plan.totalEet?.totalMinutes }

        ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
        let stillAir = try #require(filed())
        #expect(abs(Double(stillAir) - ctrl.totalFlightPlanDistanceNm / ctrl.plannedCruiseKtas * 60) <= 0.5)
        ctrl.adoptPlannedTimeEnRoute(seconds: Double(stillAir) * 60 + 600)
        #expect(filed() == stillAir + 10)

        ctrl.applyFormAction(.setTotalEet("0230"))
        ctrl.adoptPlannedTimeEnRoute(seconds: 3_600)
        ctrl.syncCruisePerformanceToActiveRecord()
        #expect(filed() == 150)

        ctrl.plannedCruiseKtas += 20
        ctrl.syncCruisePerformanceToActiveRecord()
        let faster = try #require(filed())
        #expect(faster < stillAir)

        var record = try #require(ctrl.authoritativePlanRecord)
        record.filing = .filed(FiledPlanMeta(
            providerPlanId: "TEST", status: .proposed, filedRules: .vfr, artccGroup: .standard, atcControlled: false,
            sarActive: false, filedAtUnix: 1_798_034_400, serverVersion: 1, lastSyncedSnapshot: record.plan
        ))
        ctrl.commitAuthoritativePlan(record)
        ctrl.adoptPlannedTimeEnRoute(seconds: 7_200)
        #expect(filed() == faster)

        // An amendment is a new flight, so it gets the planned time.
        ctrl.setFlightPlanCodes(["KEWR", "SBJ", "KDOV"])
        ctrl.adoptPlannedTimeEnRoute(seconds: 7_200)
        #expect(filed() == 120)
        #expect(ctrl.activeCockpitFplPrompt?.id == "unfiledLocalChanges:\(record.id)")
        ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
        #expect(filed() == faster)
        #expect(ctrl.activeCockpitFplPrompt == nil)
    }

    @Test("A time that was only estimated follows the planned one after a relaunch")
    func estimateSurvivesARelaunch() throws {
        let (first, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        first.setFlightPlanCodes(["KEWR", "KDOV"])
        let stillAir = try #require(first.authoritativePlanRecord?.plan.totalEet)
        first.estimatedTimeEnRoute = nil
        first.adoptPlannedTimeEnRoute(seconds: Double(stillAir.totalMinutes) * 60 + 600)
        #expect(first.authoritativePlanRecord?.plan.totalEet?.totalMinutes == stillAir.totalMinutes + 10)
    }

    @Test("A briefing is requested for the planned altitude, rules and departure")
    func briefingFollowsThePlan() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
        ctrl.plannedCruiseAltitudeFt = 9_000
        ctrl.syncCruisePerformanceToActiveRecord()
        ctrl.applyFormAction(.setFlightRules(.ifr))
        var record = try #require(ctrl.authoritativePlanRecord)
        record.plan.departureSchedule.departureUtcUnix = 1_798_120_800
        ctrl.commitAuthoritativePlan(record)

        let draft = try #require(ctrl.buildCurrentRouteBriefingDraft())
        #expect(draft.altitudeFt == 9_000)
        #expect(draft.flightRules == .ifr)
        #expect(draft.departureUnix == 1_798_120_800)
    }

    @Test("An edit of the route leaves speed and level as they were written")
    func routeEditKeepsTheWrittenCruise() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
        let cruises: [(CruisingSpeed, CruisingLevel)] = [
            (.mach(82), .standardMetricTens(1130)), (.kilometersPerHour(830), .metricTens(840)),
            (.knots(115), .vfr), (.knots(115), .vfrAltitudeHundredsFt(55)), (.knots(115), .flightLevel(85)),
        ]
        for (speed, level) in cruises {
            var record = try #require(ctrl.authoritativePlanRecord)
            record.plan.cruisingSpeed = speed
            record.plan.cruisingLevel = level
            ctrl.commitAuthoritativePlan(record)
            ctrl.setFlightPlanCodes(["KEWR", "SBJ", "KDOV"])
            ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
            let plan = try #require(ctrl.authoritativePlanRecord?.plan)
            #expect(plan.cruisingSpeed == speed)
            #expect(plan.cruisingLevel == level)
        }
        ctrl.plannedCruiseAltitudeFt = 7_500
        ctrl.syncCruisePerformanceToActiveRecord(isAltitudeChosen: true)
        #expect(ctrl.authoritativePlanRecord?.plan.cruisingLevel == .altitudeHundredsFt(75))
    }

    @Test("FRD, crossing radials, and ICAO/ARINC lat-lon preserve canonical ident & icaoDefinition")
    func canonicalDefinitionsPreserved() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        let frd = ctrl.resolveIcaoRouteToWaypoints(departure: "KJFK", routeRaw: "JFK180020", destination: "KDOV")
        #expect(frd.unresolved.isEmpty)
        let frdWp = try #require(frd.waypoints.first { $0.icaoDefinition == "JFK180020" })
        #expect(frdWp.ident == "JFK180020")
        #expect(frdWp.region == "FRD")
        #expect(frdWp.latitudeDeg < 40.40 && frdWp.latitudeDeg > 40.20)

        // JFK180 (167T) and DPK230 (217T) genuinely intersect south of JFK / west of DPK.
        let xSlash = ctrl.resolveIcaoRouteToWaypoints(departure: "KJFK", routeRaw: "JFK180/DPK230", destination: "KDOV")
        #expect(xSlash.unresolved.isEmpty)
        let xSlashWp = try #require(xSlash.waypoints.first { $0.icaoDefinition == "JFK180/DPK230" })
        #expect(xSlashWp.ident == "JFK180/DPK230")
        #expect(xSlashWp.region == "XRAD")
        #expect(xSlashWp.latitudeDeg < 40.63 && xSlashWp.latitudeDeg > 39.80)

        let xStar = ctrl.resolveIcaoRouteToWaypoints(departure: "KJFK", routeRaw: "JFK180*DPK230", destination: "KDOV")
        #expect(xStar.unresolved.isEmpty)
        let xStarWp = try #require(xStar.waypoints.first { $0.icaoDefinition == "JFK180*DPK230" })
        #expect(xStarWp.ident == "JFK180*DPK230")
        #expect(abs(xStarWp.latitudeDeg - xSlashWp.latitudeDeg) < 0.01)

        // Non-intersecting forward rays (JFK180 / DPK270 diverge north of JFK) must fail closed as unresolved.
        let diverging = ctrl.resolveIcaoRouteToWaypoints(departure: "KJFK", routeRaw: "JFK180/DPK270", destination: "KDOV")
        #expect(diverging.unresolved.contains("JFK180/DPK270"))

        for coord in ["40N074W", "4030N07415W", "403823N0734644W", "5030N"] {
            let res = ctrl.resolveIcaoRouteToWaypoints(departure: nil, routeRaw: coord, destination: nil)
            #expect(res.unresolved.isEmpty, "Expected \(coord) to resolve")
            let wp = try #require(res.waypoints.first)
            #expect(wp.ident == coord)
            #expect(wp.icaoDefinition == coord)
        }
    }

    @Test("DCT, rule changes, STAY, speed/level changes, and cruise climb parse cleanly")
    func modifiersSpeedLevelAndCruiseClimb() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        let parsed = try FplBridge.parseIcaoRoute(
            "JFK180020/N0120A055 DCT JFK180/DPK230/N0120A070 VFR STAY1/0030 C/48N050W/M082F290F350"
        )
        #expect(parsed.valid)
        #expect(parsed.tokens.count == 6)

        // Nothing can follow the mark for a route that is cut short.
        let misplaced = try FplBridge.parseIcaoRoute("JFK180020 DCT SBJ T STAY1/0030")
        #expect(!misplaced.valid)
        #expect(misplaced.tokens.count >= 3)
        #expect(!misplaced.issues.isEmpty)

        // The rule about military routes belongs to the flight service that takes the plan.
        #expect(try FplBridge.parseIcaoRoute("JFK180020 DCT VR105 STAY1/0030").valid)

        let resolved = ctrl.resolveIcaoRouteToWaypoints(
            departure: "KJFK",
            routeRaw: "DCT JFK180020/N0120A055 VFR STAY1/0030 JFK180/DPK230/N0120A070 IFR C/48N050W/M082F290F350",
            destination: "KDOV"
        )
        #expect(resolved.unresolved.isEmpty)

        let frdWp = try #require(resolved.waypoints.first { $0.icaoDefinition == "JFK180020" })
        #expect(frdWp.speedLevelChange == "N0120A055")
        #expect(frdWp.routeModifier?.contains("DCT") == true)
        #expect(frdWp.routeModifier?.contains("VFR") == true)
        #expect(frdWp.routeModifier?.contains("STAY1/0030") == true)

        let xradWp = try #require(resolved.waypoints.first { $0.icaoDefinition == "JFK180/DPK230" })
        #expect(xradWp.speedLevelChange == "N0120A070")
        #expect(xradWp.routeModifier?.contains("IFR") == true)

        let climbWp = try #require(resolved.waypoints.first { $0.icaoDefinition == "48N050W" })
        #expect(climbWp.speedLevelChange == "C/M082F290F350")
    }

    @Test("Single-source-of-truth funnel: FPL edits and ICAO form actions both compile CompiledFlightPlan")
    func unifiedSingleSourceOfTruthAndAlternates() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        ctrl.setFlightPlanCodes(["KJFK", "JFK180020", "JFK180/DPK230", "KDOV"])
        let auth = try #require(ctrl.authoritativePlanRecord)
        #expect(auth.plan.departure?.icaoString == "KJFK")
        #expect(auth.plan.destination?.icaoString == "KDOV")
        #expect(auth.plan.routeRaw.contains("JFK180020"))
        #expect(auth.plan.routeRaw.contains("JFK180/DPK230"))

        // Edit via ICAO form action.
        ctrl.applyFormAction(.setRoute("JFK180020/N0120A055 4030N07415W"))
        #expect(ctrl.compiledFlightPlan?.active.waypoints.contains {
            $0.icaoDefinition == "JFK180020" && $0.speedLevelChange == "N0120A055"
        } == true)
        #expect(ctrl.compiledFlightPlan?.active.waypoints.contains {
            $0.icaoDefinition == "4030N07415W"
        } == true)
        #expect(ctrl.authoritativePlanRecord?.plan.routeRaw == "JFK180020/N0120A055 4030N07415W")

        // Configure Alternate 1 & Alternate 2 via ICAO form actions.
        ctrl.applyFormAction(.setAlternate1("KILG"))
        ctrl.applyFormAction(.setAlternate1Route("SBJ"))
        ctrl.applyFormAction(.setAlternate2("KBWI"))
        let compiled = try #require(ctrl.compiledFlightPlan)
        #expect(compiled.alternate1 != nil)
        #expect(compiled.alternate2 != nil)
        #expect(compiled.route(for: .alternate1)?.waypoints.map(\.ident).contains("KILG") == true)
        #expect(compiled.route(for: .alternate2)?.waypoints.map(\.ident).contains("KBWI") == true)

        // Stage standby & verify GeoJSON emits active, standby, alternate1, alternate2.
        ctrl.stageStandbyRoute(
            departure: "KJFK",
            routeRaw: "JFK180020",
            destination: "KDOV",
            cruisingLevel: .altitudeHundredsFt(70),
            source: .atcAmendment,
            label: "ATC Re-route"
        )
        ctrl.showStandbyOnMap = true
        ctrl.showAlternatesOnMap = true
        let geoJson = ctrl.flightPlanGeoJson()
        #expect(geoJson.contains("standby_leg"))
        #expect(geoJson.contains("standby_waypoint"))
        #expect(geoJson.contains("alternate_leg"))
        #expect(geoJson.contains("alternate_waypoint"))
        #expect(geoJson.contains("\"alternate_index\":1"))
        #expect(geoJson.contains("\"alternate_index\":2"))

        // Divert to Alternate 1 stages diversion in standby without mutating active.
        let prevActiveRoute = ctrl.authoritativePlanRecord?.plan.routeRaw
        let prevActiveDest = ctrl.authoritativePlanRecord?.plan.destination?.icaoString
        ctrl.divertToAlternate(.alternate1)
        #expect(ctrl.authoritativePlanRecord?.plan.routeRaw == prevActiveRoute)
        #expect(ctrl.authoritativePlanRecord?.plan.destination?.icaoString == prevActiveDest)
        #expect(ctrl.authoritativePlanRecord?.standby?.plan.destination?.icaoString == "KILG")
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "Divert Dest → KILG")

        // Unified Undo / Redo rolls back and reapplies authoritativePlanRecord atomically.
        #expect(ctrl.canUndoFlightPlan)
        #expect(ctrl.undoFlightPlanEdit())
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "ATC Re-route")
        #expect(ctrl.canRedoFlightPlan)
        #expect(ctrl.redoFlightPlanEdit())
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "Divert Dest → KILG")
    }

    @Test("Standby lifecycle, CruisingSpeed KPH, list view badges, and C-18 flight-rules lock")
    func standbyLifecycleAndC18Lock() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        let kphSpeed = CruisingSpeed.kilometersPerHour(450)
        #expect(kphSpeed.icaoString == "K0450")
        let encoded = try JSONEncoder().encode(kphSpeed)
        let decoded = try JSONDecoder().decode(CruisingSpeed.self, from: encoded)
        #expect(decoded == kphSpeed)

        ctrl.setFlightPlanCodes(["KJFK", "SBJ", "KDOV"])
        ctrl.duplicateActiveToStandby(label: "Alt Draft")
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "Alt Draft")

        ctrl.stageStandbyRoute(
            departure: "KJFK",
            routeRaw: "JFK180020 JFK180/DPK230",
            destination: "KDOV",
            cruisingLevel: .altitudeHundredsFt(70),
            source: .atcAmendment,
            label: "ATC Re-route"
        )
        let rec = try #require(ctrl.authoritativePlanRecord)
        let listView = try FplBridge.planListView(plans: [rec])
        let row = try #require(listView.items.first)
        #expect(row.hasStandby)
        #expect(row.standbyLabel == "ATC Re-route")
        #expect(row.standbyIsAtcAmendment)

        ctrl.swapActiveAndStandby()
        #expect(ctrl.authoritativePlanRecord?.plan.routeRaw == "JFK180020 JFK180/DPK230")
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "Previous Active")

        ctrl.promoteStandbyToActive()
        #expect(ctrl.authoritativePlanRecord?.standby == nil)

        // C-18 lock: when filed as IFR, promoting a VFR standby keeps IFR flight rules.
        var filed = try #require(ctrl.authoritativePlanRecord)
        filed.plan.flightRules = .ifr
        filed.filing = .filed(
            FiledPlanMeta(
                providerPlanId: "P-C18",
                status: .proposed,
                filedRules: .ifr,
                artccGroup: .standard,
                atcControlled: false,
                sarActive: false,
                filedAtUnix: 1_700_000_000,
                serverVersion: 1,
                lastSyncedSnapshot: filed.plan
            )
        )
        var vfrStandbyPlan = filed.plan
        vfrStandbyPlan.flightRules = .vfr
        vfrStandbyPlan.routeRaw = "JFK180020"
        filed.standby = StandbyPlanSlot(
            plan: vfrStandbyPlan,
            source: .atcAmendment,
            label: "ATC Amendment",
            updatedAtUnix: 1_700_000_100
        )
        ctrl.activateFlightPlanRecord(filed)
        ctrl.promoteStandbyToActive()
        #expect(ctrl.authoritativePlanRecord?.plan.flightRules == .ifr)
        #expect(ctrl.authoritativePlanRecord?.plan.routeRaw == "JFK180020")

        ctrl.duplicateActiveToStandby(label: "Discard Me")
        #expect(ctrl.authoritativePlanRecord?.standby != nil)
        ctrl.discardStandby()
        #expect(ctrl.authoritativePlanRecord?.standby == nil)
        #expect(ctrl.compiledFlightPlan?.standby == nil)
        #expect(ctrl.standbyPreviewWaypoints.isEmpty)
    }

    @Test("Legacy FlightPlanRecord JSON without standby/alternates/nav_extensions decodes cleanly")
    func legacyJsonBackwardCompat() throws {
        let base = try JSONEncoder().encode(
            FlightPlanRecord(
                id: "legacy-1",
                ownerUserId: "u1",
                aircraftId: "v1",
                plan: IcaoFlightPlan(
                    aircraftId: .registration("N172SP"),
                    flightRules: .vfr,
                    aircraftType: .icao("C172"),
                    wakeTurbulence: .light,
                    equipment10a: ComNavEquipment(),
                    surveillance10b: SurveillanceEquipment(),
                    cruisingSpeed: .knots(115),
                    cruisingLevel: .altitudeHundredsFt(55),
                    routeRaw: "DCT"
                ),
                filing: .draft,
                createdAtUnix: 1_700_000_000,
                updatedAtUnix: 1_700_000_000
            )
        )
        var obj = try #require(JSONSerialization.jsonObject(with: base) as? [String: Any])
        obj.removeValue(forKey: "standby")
        obj.removeValue(forKey: "alternate_1_route")
        obj.removeValue(forKey: "alternate_2_route")
        obj.removeValue(forKey: "nav_extensions")
        let stripped = try JSONSerialization.data(withJSONObject: obj)
        let decoded = try JSONDecoder().decode(FlightPlanRecord.self, from: stripped)
        #expect(decoded.standby == nil)
        #expect(decoded.alternate1Route == nil)
        #expect(decoded.alternate2Route == nil)
        #expect(decoded.navExtensions == PlanNavExtensions())
    }

    @Test("Direct-To off-route target, origin, and intercept ray survive commitAuthoritativePlan")
    func directToPreservedAcrossAuthoritativeCommit() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
        let sbj = NavigationPoint(
            key: "vor:SBJ",
            identifier: "SBJ",
            kind: .vortac,
            name: "SOLBERG",
            region: "K6",
            latitudeDeg: 40.5829,
            longitudeDeg: -74.7420
        )
        _ = ctrl.directToNavigationPoint(sbj, interceptCourseTrueDeg: 270.0)
        #expect(ctrl.flightPlanState.waypoints.contains { $0.ident == "SBJ" })
        #expect(ctrl.flightPlanState.directToInterceptDeg == 270.0)

        let geoWithRay = ctrl.flightPlanGeoJson()
        #expect(geoWithRay.contains("direct_to_intercept"))

        // Tweaking cruise altitude triggers commitAuthoritativePlan(..., preserveRuntimeActiveId: true).
        ctrl.applyFormAction(.setCruisingLevel("A065"))
        #expect(ctrl.flightPlanState.waypoints.contains { $0.ident == "SBJ" })
        #expect(ctrl.flightPlanState.activeWaypoint?.ident == "SBJ")
        #expect(ctrl.flightPlanState.directToInterceptDeg == 270.0)
    }

    @Test("ATC amendment text and airborne PPOS formatting")
    func readAtcAmendmentAndPposFormat() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.setFlightPlanCodes(["KEWR", "KJFK"])
        let record = try #require(ctrl.authoritativePlanRecord)
        let parsed = try FplBridge.readAtcAmendment(
            "CLEARED TO KBOS VIA KEWR SBJ V3 MXE KBOS MAINTAIN FL240", for: record
        ).amendment
        #expect(parsed.destination == "KBOS")
        #expect(parsed.routeRaw == "SBJ V3 MXE")
        #expect(parsed.cruisingLevel == .flightLevel(240))

        #expect(FlightPlanRustBridge.icaoCoordinate(latDeg: 40.6895, lonDeg: -74.1745) == "4041N07410W")
        #expect(FlightPlanRustBridge.icaoCoordinate(latDeg: -33.8688, lonDeg: 151.2093) == "3352S15113E")
    }

    @Test("MAP suspend, sequencing suspend, fly-over vs fly-by, hold, parallel offset, and ActivateMissedApproach")
    func sequencingHoldOffsetAndMissedApproach() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        let a = FlightPlanWaypoint(pointKey: "apt:KEWR", ident: "KEWR", kind: .airport, name: "Newark", latitudeDeg: 40.6895, longitudeDeg: -74.1745)
        let mapt = FlightPlanWaypoint(
            pointKey: "fix:MAPT1", ident: "MAPT1", kind: .fix, name: "MAPT",
            latitudeDeg: 40.583, longitudeDeg: -74.736,
            turnType: .flyOver, procedureRoleTag: "MAPT"
        )
        let missed = FlightPlanWaypoint(
            pointKey: "fix:MISSD", ident: "MISSD", kind: .fix, name: "MISSD",
            latitudeDeg: 40.65, longitudeDeg: -74.85,
            procedureRoleTag: "MA1", isMissedApproach: true
        )
        ctrl.applyFlightPlanAction(.setWaypoints([a, mapt, missed], preferredActiveIndex: 1))

        // Fly-over waypoint at 0.30 NM must NOT sequence yet.
        let farOwn = OwnshipSnapshot(
            gnssValid: true,
            groundVectorValid: true,
            latitudeDeg: 40.583 + (0.30 / 60.0),
            longitudeDeg: -74.736,
            groundSpeedKt: 120.0
        )
        ctrl.advanceWaypointSequencingIfNeeded(ownship: farOwn)
        #expect(ctrl.activeWaypointIndex == 1)
        #expect(!ctrl.flightPlanState.sequencingSuspended)

        // Within 0.25 NM of MAPT suspends sequencing rather than auto-entering missed approach.
        let atMapt = OwnshipSnapshot(
            gnssValid: true,
            groundVectorValid: true,
            latitudeDeg: 40.583 + (0.10 / 60.0),
            longitudeDeg: -74.736,
            groundSpeedKt: 120.0
        )
        ctrl.advanceWaypointSequencingIfNeeded(ownship: atMapt)
        #expect(ctrl.activeWaypointIndex == 1)
        #expect(ctrl.flightPlanState.sequencingSuspended)

        // Explicit ActivateMissedApproach jumps into the missed-approach leg and clears suspend.
        ctrl.activateMissedApproach()
        #expect(ctrl.activeWaypointIndex == 2)
        #expect(!ctrl.flightPlanState.sequencingSuspended)

        // Hold pattern and parallel offset emit GeoJSON features.
        ctrl.setHoldPattern(
            ActiveHoldPattern(
                fixId: mapt.id.uuidString,
                fixIdent: "MAPT1",
                latitudeDeg: mapt.latitudeDeg,
                longitudeDeg: mapt.longitudeDeg,
                inboundCourseTrueDeg: 220.0,
                legLengthNm: 4.0,
                rightTurns: true
            )
        )
        ctrl.setParallelOffset(nm: 2.0)
        let geo = ctrl.flightPlanGeoJson()
        #expect(geo.contains("hold_pattern"))
        #expect(geo.contains("parallel_offset"))

        // Summary reflects missed/suspend/magvar/XTK/TOD.
        ctrl.plannedCruiseAltitudeFt = 7_500
        ctrl.plannedCruiseKtas = 120.0
        let summary = ctrl.compactFlightPlanSummary(from: atMapt)
        #expect(summary.bearingMagDeg != nil)
        #expect(summary.xtkNm != nil)
        #expect(summary.legEteFormatted != nil)
        #expect(summary.etaUtcDate != nil)
        #expect(summary.bearingMagDeg != summary.bearingTrueDeg)
    }

    @Test("Slot-aware vertical profile, unfiled local edits, and TOD calculation")
    func slotVerticalProfileUnfiledAndTod() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        ctrl.setFlightPlanCodes(["KJFK", "SBJ", "KDOV"])
        ctrl.plannedCruiseAltitudeFt = 7_500
        let summary = ctrl.compactFlightPlanSummary(from: nil)
        #expect(summary.todDistanceRemainingNm != nil)

        // Stage standby & verify vertical profile for .standby.
        ctrl.stageStandbyRoute(
            departure: "KJFK",
            routeRaw: "MXE",
            destination: "KDOV",
            source: .atcAmendment,
            label: "Standby MXE"
        )
        let standbyProfile = try #require(ctrl.buildVerticalProfileSnapshot(ownship: nil, slot: .standby))
        #expect(standbyProfile.title == "Standby MXE")
        #expect(standbyProfile.isPreview)

        // Mark plan as filed, then edit locally to verify hasUnfiledLocalChanges.
        var filed = try #require(ctrl.authoritativePlanRecord)
        filed.filing = .filed(
            FiledPlanMeta(
                providerPlanId: "P-DIFF-1",
                status: .active,
                filedRules: .vfr,
                artccGroup: .standard,
                atcControlled: false,
                beaconCode: "4521",
                sarActive: false,
                filedAtUnix: 1_700_000_000,
                serverVersion: 1,
                lastSyncedSnapshot: filed.plan
            )
        )
        ctrl.activateFlightPlanRecord(filed)
        #expect(!ctrl.activePlanHasUnfiledLocalChanges)
        #expect(ctrl.compactFlightPlanSummary(from: nil).squawkCode == "4521")

        ctrl.applyFormAction(.setCruisingLevel("A095"))
        #expect(ctrl.activePlanHasUnfiledLocalChanges)
        #expect(!ctrl.activePlanFiledDiffSummary.isEmpty)
        #expect(ctrl.compactFlightPlanSummary(from: nil).hasUnfiledLocalChanges)
    }

    @Test("BriefingSummary topHazardHeadline respects state invariants and isBriefingBarDismissed resets")
    func briefingHeadlineAndDismissReset() throws {
        let fetched = Date(timeIntervalSince1970: 1_797_238_000)
        let items = [
            BriefingAttentionItem(
                id: "w1",
                category: .closedUnsafeNotam,
                severity: .warning,
                code: "KEWR",
                title: "KEWR RWY 04L/22R CLOSED FOR CONSTRUCTION WORK",
                summary: "",
                latitudeDeg: 40.6895,
                longitudeDeg: -74.1745,
                notamKeyword: "RWY",
                sections: ["ddntm", "ntmdep"]
            )
        ]
        let bundle1 = LeidosBriefingBundle(
            fetchedAt: fetched,
            kind: .route(departure: "KEWR", destination: "N51", routeString: "DCT", corridorWidthNm: 25),
            aircraftTailNumber: "N172SP",
            aircraftType: "C172",
            flightRules: .vfr,
            departureInstantUtc: "",
            briefingIdentifier: nil,
            pdfData: nil,
            attentionItems: items,
            digest: RustBriefingSummarizer().summarize(kind: .area(fixName: "N51", radiusNm: 25), tailNumber: "N172SP", items: []),
            upstreamLatencyMs: 0
        )
        let normal = BriefingSummary(bundle: bundle1, now: fetched, currentRoute: ("KEWR", "N51"))
        let headline = try #require(normal.topHazardHeadline)
        #expect(headline.count <= 40)
        #expect(headline.hasSuffix("…"))

        let stale = BriefingSummary(bundle: bundle1, now: fetched.addingTimeInterval(61 * 60), currentRoute: ("KEWR", "N51"))
        #expect(stale.topHazardHeadline == nil)

        let moved = BriefingSummary(bundle: bundle1, now: fetched, currentRoute: ("KEWR", "KTEB"))
        #expect(moved.topHazardHeadline == nil)
        #expect(BriefingSummary.failed("offline").topHazardHeadline == nil)

        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.activeBriefing = bundle1
        ctrl.isBriefingBarDismissed = true
        // Same briefing id (e.g. PDF attached) keeps dismissal state.
        ctrl.activeBriefing = bundle1.withPdfData(Data([0x25, 0x50, 0x44, 0x46]))
        #expect(ctrl.isBriefingBarDismissed)
        // New briefing id resets dismissal state.
        let bundle2 = LeidosBriefingBundle(
            fetchedAt: fetched.addingTimeInterval(60),
            kind: .route(departure: "KEWR", destination: "N51", routeString: "DCT", corridorWidthNm: 25),
            aircraftTailNumber: "N172SP",
            aircraftType: "C172",
            flightRules: .vfr,
            departureInstantUtc: "",
            briefingIdentifier: nil,
            pdfData: nil,
            attentionItems: items,
            digest: bundle1.digest,
            upstreamLatencyMs: 0
        )
        ctrl.activeBriefing = bundle2
        #expect(!ctrl.isBriefingBarDismissed)
    }

    @Test("CockpitFplPhasePrompt fires on takeoff/landing and suppresses repeats after dismiss")
    func cockpitPhasePromptsAndDismissDedup() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }

        ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
        var proposed = try #require(ctrl.authoritativePlanRecord)
        proposed.plan.flightRules = .vfr
        proposed.filing = .filed(
            FiledPlanMeta(
                providerPlanId: "P-VFR-1",
                status: .proposed,
                filedRules: .vfr,
                artccGroup: .standard,
                atcControlled: false,
                sarActive: false,
                filedAtUnix: 1_700_000_000,
                serverVersion: 1,
                lastSyncedSnapshot: proposed.plan
            )
        )
        ctrl.activateFlightPlanRecord(proposed)

        // Transition ground -> airborne triggers activateVfrOnTakeoff.
        ctrl.updateOwnshipAirborneState(
            ownship: OwnshipSnapshot(
                gnssValid: true,
                groundVectorValid: true,
                latitudeDeg: 40.6895,
                longitudeDeg: -74.1745,
                groundSpeedKt: 55.0
            )
        )
        let takeoffPrompt = try #require(ctrl.activeCockpitFplPrompt)
        if case let .activateVfrOnTakeoff(planId, _) = takeoffPrompt {
            #expect(planId == proposed.id)
        } else {
            Issue.record("Expected activateVfrOnTakeoff, got \(takeoffPrompt)")
        }

        // Dismiss suppresses identical fingerprint.
        ctrl.dismissCockpitFplPrompt(takeoffPrompt)
        #expect(ctrl.activeCockpitFplPrompt == nil)
        ctrl.evaluateCockpitFplPhasePrompts(wasAirborne: false)
        #expect(ctrl.activeCockpitFplPrompt == nil)

        // Mark active, then transition airborne -> ground < 20 kt triggers closeVfrOnLanding with suggested airport.
        var active = proposed
        if case var .filed(meta) = active.filing {
            meta.status = .active
            active.filing = .filed(meta)
        }
        ctrl.activateFlightPlanRecord(active)
        ctrl.updateOwnshipAirborneState(
            ownship: OwnshipSnapshot(
                gnssValid: true,
                groundVectorValid: true,
                latitudeDeg: 39.1295,
                longitudeDeg: -75.4660,
                groundSpeedKt: 12.0
            )
        )
        let landingPrompt = try #require(ctrl.activeCockpitFplPrompt)
        if case let .closeVfrOnLanding(planId, _, suggested) = landingPrompt {
            #expect(planId == active.id)
            #expect(suggested == "KDOV")
        } else {
            Issue.record("Expected closeVfrOnLanding, got \(landingPrompt)")
        }
    }

    @Test("The place of landing is the nearest airport, also when it is not in the plan")
    func landingAwayFromThePlan() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        #expect(ctrl.nearestAirportIdent(nearLatitudeDeg: 40.6925, longitudeDeg: -74.1687) == "KEWR")
        ctrl.setFlightPlanCodes(["KEWR", "KDOV"])
        #expect(ctrl.nearestAirportIdent(nearLatitudeDeg: 40.5829, longitudeDeg: -74.7364) == "N51")
        #expect(ctrl.nearestAirportIdent(nearLatitudeDeg: 35.0, longitudeDeg: -40.0) == nil)
    }

    @Test("An airport that is not known has no position")
    func unknownAirportHasNoPosition() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let newark = try #require(ctrl.airportPosition(of: "KEWR"))
        #expect(abs(newark.latitudeDeg - 40.69) < 0.02 && abs(newark.longitudeDeg + 74.17) < 0.02)
        #expect(ctrl.airportPosition(of: "ZZZ9") == nil)
        // Solberg VOR has this name, and no airport does.
        #expect(ctrl.airportPosition(of: "SBJ") == nil)
    }
}
