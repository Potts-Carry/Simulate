import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Words of a route that no point stands for")
struct UnreadRoutePartsTests {
    private static let filed = "SBJ UL612 MXE V29 ENO"

    private func makeController(route: String = filed, destination: AerodromeLocation = .airportIdentifier("KTEB")) throws
        -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("unread-parts-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ctrl = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: dir.path)
        ctrl.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        var record = try ctrl.ensureActiveFlightPlanRecord()
        record.plan.departure = .airportIdentifier("KEWR")
        record.plan.destination = destination
        record.plan.routeRaw = route
        ctrl.commitAuthoritativePlan(record, preserveRuntimeActiveId: false)
        return (ctrl, dir)
    }

    private func text(_ ctrl: FlightDeckController, _ slot: PlanSlotId) -> String? {
        let record = ctrl.authoritativePlanRecord
        switch slot {
        case .active: return record?.plan.routeRaw
        case .standby: return record?.standby?.plan.routeRaw
        case .alternate1: return record?.alternate1Route?.routeRaw
        case .alternate2: return record?.alternate2Route?.routeRaw
        }
    }

    @Test("An edit leaves them in the text, in every route", arguments: [PlanSlotId.active, .standby])
    func wordsStayInPlace(_ slot: PlanSlotId) throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.duplicateActiveToStandby()
        #expect(ctrl.compiledRoute(for: slot)?.unresolvedTokens == ["UL612"])

        ctrl.appendTokens(["CYN"], to: slot, at: ctrl.waypoints(for: slot).count - 1)
        #expect(text(ctrl, slot) == Self.filed + " CYN")
        ctrl.applyFlightPlanAction(.removeWaypointAtIndex(1), to: slot)
        #expect(text(ctrl, slot) == "UL612 MXE V29 ENO CYN")
        #expect(ctrl.compiledRoute(for: slot)?.unresolvedTokens == ["UL612"])
        ctrl.applyFlightPlanAction(.reverseRoute, to: slot)
        #expect(text(ctrl, slot) == "CYN ENO V29 MXE UL612")

        let unread = try #require(ctrl.compiledRoute(for: slot)?.unread)
        let part = try #require(unread.unresolved.first).part
        #expect(unread.point(before: part, in: ctrl.waypoints(for: slot))?.ident == "MXE")
        ctrl.applyFlightPlanAction(.removeUnreadPart(part), to: slot)
        #expect(text(ctrl, slot) == "CYN ENO V29 MXE")
        #expect(ctrl.compiledRoute(for: slot)?.unresolvedTokens == [])

        #expect(ctrl.undoFlightPlanEdit())
        #expect(text(ctrl, slot) == "CYN ENO V29 MXE UL612")
        #expect(ctrl.compiledRoute(for: slot)?.unresolvedTokens == ["UL612"])
    }

    @Test("An alternate route and a new draft keep them, too")
    func wordsStayInAlternatesAndDrafts() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let draft = try ctrl.createFlightPlanDraftFromActiveRoute()
        #expect(draft.plan.routeRaw == Self.filed)
        #expect(draft.plan.destination == .airportIdentifier("KTEB"))

        var record = try #require(ctrl.authoritativePlanRecord)
        record.plan.alternate1 = .airportIdentifier("KILG")
        record.alternate1Route = AlternateRoutePlan(destination: .airportIdentifier("KILG"), routeRaw: "SBJ UL612 MXE")
        ctrl.commitAuthoritativePlan(record, preserveRuntimeActiveId: true)
        ctrl.appendTokens(["DQO"], to: .alternate1, at: ctrl.waypoints(for: .alternate1).count - 1)
        #expect(text(ctrl, .alternate1) == "SBJ UL612 MXE DQO")
        #expect(ctrl.compiledRoute(for: .alternate1)?.unresolvedTokens == ["UL612"])
    }

    @Test("A reversed route names the procedures that it does not have any more", arguments: [PlanSlotId.active, .standby])
    func reversedRoute(_ slot: PlanSlotId) throws {
        let (ctrl, dir) = try makeController(route: "SBJ V3 MXE")
        defer { try? FileManager.default.removeItem(at: dir) }
        let arrival = try #require(ctrl.availableCifpProcedures(forAirport: "KTEB", kind: .star).first {
            !$0.enrouteOrFeederTransitions.isEmpty
        })
        let entry = try #require(arrival.enrouteOrFeederTransitions.first)
        var record = try #require(ctrl.authoritativePlanRecord)
        record.plan.routeRaw = "SBJ V3 MXE DCT \(entry.ident) \(arrival.procedureIdent)"
        ctrl.commitAuthoritativePlan(record, preserveRuntimeActiveId: false)
        ctrl.duplicateActiveToStandby()
        #expect(ctrl.compiledRoute(for: slot)?.unresolvedTokens == [])

        #expect(ctrl.reverseRoute(of: slot) == [arrival.shortBadge])
        #expect(ctrl.reverseRoute(of: slot) == [])
        #expect(text(ctrl, slot)?.contains("SBJ V3 MXE") == true)
    }

    @Test("An aerodrome without a location indicator stays the end of the flight")
    func aerodromeWithoutIndicator() throws {
        let (ctrl, dir) = try makeController(route: "SBJ V3 MXE", destination: .zzzz)
        defer { try? FileManager.default.removeItem(at: dir) }
        #expect(ctrl.compiledRoute(for: .active)?.unresolvedTokens == [])
        ctrl.appendTokens(["CYN"], to: .active)
        let plan = try #require(ctrl.authoritativePlanRecord?.plan)
        #expect(plan.destination == .zzzz)
        #expect(plan.routeRaw == "SBJ V3 MXE CYN")
        #expect(ctrl.flightPlanWaypoints.last?.ident == "CYN")
    }

    @Test("A point taken out of an airway leaves a text that reads as the points that are left")
    func airwayWithoutAPoint() throws {
        let (ctrl, dir) = try makeController(route: "SBJ V3 MXE V29 ENO")
        defer { try? FileManager.default.removeItem(at: dir) }
        let filed = ctrl.flightPlanWaypoints.map(\.ident)
        #expect(filed.count > 6)
        for ident in filed.dropFirst().dropLast() {
            let point = try #require(ctrl.flightPlanWaypoints.first { $0.ident == ident })
            ctrl.removeFlightPlanWaypoint(id: point.id)
            let left = ctrl.flightPlanWaypoints.map(\.ident)
            #expect(left == filed.filter { $0 != ident })
            let record = try #require(ctrl.authoritativePlanRecord)
            #expect(ctrl.compileFlightPlan(record: record).active.waypoints.map(\.ident) == left)
            #expect(ctrl.undoFlightPlanEdit())
        }
    }

    @Test("A pasted route keeps the words that are not known")
    func pastedRoute() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let result = ctrl.importExternalFlightPlan(textOrUrlString: "KEWR SBJ UL612 LHR KXXZ")
        #expect(result.unresolvedTokens == ["UL612", "LHR", "KXXZ"])
        #expect(result.message.contains("LHR (did you mean EGLL?)"))
        let plan = try #require(ctrl.authoritativePlanRecord?.plan)
        #expect(plan.routeRaw == "SBJ UL612 LHR")
        #expect(plan.destination == .airportIdentifier("KXXZ"))
        #expect(ctrl.routeGeometry(of: try #require(ctrl.authoritativePlanRecord)).unresolved == result.unresolvedTokens)
    }

    @Test("A route typed into the search keeps the words that are not known, and names them")
    func plannedRoute() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let said = ctrl.planRoute(["KEWR", "SBJ", "XYZZY", "V3", "MXE", "KDOV"])
        #expect(said.contains("Not found: XYZZY."))
        #expect(ctrl.flightPlanState.unread.unresolved.map(\.text) == ["XYZZY", "V3"])
        #expect(ctrl.authoritativePlanRecord?.plan.routeRaw == "SBJ XYZZY V3 MXE")

        let known = ctrl.planRoute(["EWR", "SBJ", "DOV"])
        #expect(known == "Route EWR → SBJ → DOV loaded")
        #expect(ctrl.flightPlanState.unread.unresolved.isEmpty)
    }

    @Test("Words that are no route leave the flight plan as it is")
    func searchWordsAreNoRoute() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        _ = ctrl.planRoute(["KEWR", "SBJ", "KDOV"])
        let before = ctrl.flightPlanWaypoints
        let said = ctrl.planRoute(["NEVER", "HEARD"])
        #expect(said.contains("has not changed") && said.contains("NEVER, HEARD"))
        #expect(ctrl.flightPlanWaypoints == before)
    }

    @Test("A flight plan file keeps the points that are not known")
    func importedFile() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let point = { (name: String, type: String) in
            "<route-point><waypoint-identifier>\(name)</waypoint-identifier><waypoint-type>\(type)</waypoint-type></route-point>"
        }
        let file = """
        <?xml version="1.0" encoding="utf-8"?>
        <flight-plan xmlns="http://www8.garmin.com/xmlschemas/FlightPlan/v1"><route><route-name>TEST</route-name>
        \(point("KEWR", "AIRPORT"))\(point("SBJ", "VOR"))\(point("XYZZY", "INT"))\(point("KDOV", "AIRPORT"))
        </route></flight-plan>
        """
        let result = ctrl.importExternalFlightPlan(data: Data(file.utf8))
        #expect(result.succeeded && !result.isComplete)
        #expect(result.unresolvedTokens == ["XYZZY"])
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["KEWR", "SBJ", "KDOV"])
        #expect(ctrl.authoritativePlanRecord?.plan.routeRaw == "SBJ XYZZY")
    }
}
