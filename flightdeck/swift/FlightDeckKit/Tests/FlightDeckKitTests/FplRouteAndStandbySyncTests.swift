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

        let badMtr = try FplBridge.parseIcaoRoute("JFK180020 DCT VR105 STAY1/0030")
        #expect(!badMtr.valid)
        #expect(badMtr.tokens.count >= 3)
        #expect(!badMtr.issues.isEmpty)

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
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "Divert → KILG")

        // Unified Undo / Redo rolls back and reapplies authoritativePlanRecord atomically.
        #expect(ctrl.canUndoFlightPlan)
        #expect(ctrl.undoFlightPlanEdit())
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "ATC Re-route")
        #expect(ctrl.canRedoFlightPlan)
        #expect(ctrl.redoFlightPlanEdit())
        #expect(ctrl.authoritativePlanRecord?.standby?.label == "Divert → KILG")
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
}
