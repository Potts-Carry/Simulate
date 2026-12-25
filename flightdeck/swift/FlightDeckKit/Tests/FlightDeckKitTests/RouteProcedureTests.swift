import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Departures and arrivals in route text")
struct RouteProcedureTests {
    private func makeController() throws -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("route-procedure-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ctrl = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: dir.path)
        ctrl.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        return (ctrl, dir)
    }

    /// An arrival at Teterboro of the current cycle, and the point where one of its transitions starts.
    private func arrival(_ ctrl: FlightDeckController) throws -> (name: String, entry: String) {
        let arrivals = ctrl.availableCifpProcedures(forAirport: "KTEB", kind: .star)
        let star = try #require(arrivals.first { !$0.enrouteOrFeederTransitions.isEmpty })
        return (star.procedureIdent, try #require(star.enrouteOrFeederTransitions.first).ident)
    }

    @Test("A pasted route follows its arrival and can be sent")
    func pastedArrival() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let star = try arrival(ctrl)
        let result = ctrl.importExternalFlightPlan(textOrUrlString: "KBOS \(star.entry) \(star.name) KTEB")
        #expect(result.isComplete)
        let route = ctrl.flightPlanWaypoints
        #expect(route.first?.ident == "KBOS" && route.last?.ident == "KTEB")
        #expect(route.count > 4)
        #expect(route[1].ident == star.entry)
        #expect(route.dropFirst().dropLast().allSatisfy { $0.airwayOrProcedureTag == "STAR \(star.name)" })
        #expect(ctrl.activeFlightPlanRecord?.plan.routeRaw == "\(star.entry) \(star.name)")

        ctrl.clearLoadedProcedure(kind: .star)
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["KBOS", star.entry, "KTEB"])
    }

    @Test("A pasted ICAO message brings its airports, route and arrival")
    func pastedMessage() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let star = try arrival(ctrl)
        let message = """
        (FPL-N918SK-IG
        -C182/L-SDFGR/LB1
        -KBOS1530
        -N0140A060 DCT \(star.entry) \(star.name)
        -KTEB0045 KILG
        -PBN/B2C2D2)
        """
        let result = ctrl.importExternalFlightPlan(textOrUrlString: message)
        #expect(result.isComplete)
        #expect(ctrl.flightPlanWaypoints.first?.ident == "KBOS" && ctrl.flightPlanWaypoints.last?.ident == "KTEB")
        #expect(ctrl.flightPlanWaypoints.count > 4)
        #expect(ctrl.activeFlightPlanRecord?.plan.routeRaw.hasSuffix("\(star.entry) \(star.name)") == true)
    }

    @Test("An arrival typed before the destination or after a complete route goes to the same place")
    func typedArrival() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let star = try arrival(ctrl)
        let route = ctrl.appendRouteTokensWithCifp(["KBOS", star.entry, "KTEB"], onto: []).updated
        let between = ctrl.insertRouteTokens([star.name], into: route, at: 2)
        let after = ctrl.insertRouteTokens([star.name], into: route, at: route.count)
        #expect(between.unresolved.isEmpty && after.unresolved.isEmpty)
        #expect(between.route.map(\.ident) == after.route.map(\.ident))
        #expect(after.route.count > 4)
    }

    /// Types `text` into a route field letter by letter, as the field of the app reads it.
    private func type(
        _ text: String, into route: inout [FlightPlanWaypoint], _ ctrl: FlightDeckController
    ) -> String {
        var field = ""
        for letter in text {
            let edit = FlightPlanRustBridge.editRouteField(field + String(letter), inserted: String(letter))
            field = edit.open
            guard !edit.finished.isEmpty else { continue }
            let read = ctrl.insertRouteTokens(edit.finished, into: route, at: route.count)
            route = read.route
            field = FlightPlanRustBridge.routeFieldText(unread: read.unresolved, open: edit.open)
        }
        return field
    }

    @Test("A route typed letter by letter is the pasted one", arguments: [
        "KSFO TRUKN2 ORRCA KDCA", "KEWR SBJ V3 MXE N51", "KEWR SBJ DCT MXE KTEB",
    ])
    func typedByLetter(_ text: String) throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let pasted = ctrl.appendRouteTokensWithCifp(RouteAsciiInput.words(from: text), onto: [])
        #expect(pasted.unresolved.isEmpty)
        var route: [FlightPlanWaypoint] = []
        #expect(type(text + " ", into: &route, ctrl) == "")
        #expect(route.map(\.ident) == pasted.updated.map(\.ident))
    }

    @Test("A point picked after a departure or an airway ends it", arguments: [
        ("KSFO", "TRUKN2", "ORRCA"), ("KEWR SBJ", "V3", "MXE"),
    ])
    func pickedPoint(_ before: String, _ word: String, _ end: String) throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        var route: [FlightPlanWaypoint] = []
        #expect(type("\(before) \(word) ", into: &route, ctrl) == "\(word) ")
        let pasted = ctrl.appendRouteTokensWithCifp([word, end], onto: route).updated
        let point = try #require(pasted.last)
        let picked = ctrl.insertPickedPoint(point, after: [word], into: route, at: route.count)
        #expect(picked.unresolved.isEmpty)
        #expect(picked.route.map(\.ident) == pasted.map(\.ident))
        #expect(picked.route.count > route.count + 1)

        // The word does not lead to another point, which is added alone.
        let other = try #require(ctrl.appendRouteTokensWithCifp(["KORD"], onto: []).updated.first)
        let apart = ctrl.insertPickedPoint(other, after: ["XYZZY"], into: route, at: route.count)
        #expect(apart.unresolved == ["XYZZY"])
        #expect(apart.route.map(\.ident) == route.map(\.ident) + ["KORD"])
    }

    @Test("A departure typed word by word flies the same points as a pasted one")
    func typedDeparture() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let sid = try #require(ctrl.availableCifpProcedures(forAirport: "KSFO", kind: .sid).first {
            $0.enrouteOrFeederTransitions.count > 1 && $0.transitions.allSatisfy { $0.phase != 1 }
        })
        let exit = try #require(sid.enrouteOrFeederTransitions.first).ident
        let words = ["KSFO", sid.procedureIdent, exit, "KORD"]
        let pasted = ctrl.appendRouteTokensWithCifp(words, onto: []).updated
        #expect(pasted.count > 3)

        // The field reads every word at its space, and keeps one that is not read for the next word.
        var route: [FlightPlanWaypoint] = []
        var kept: [String] = []
        for word in words {
            let read = ctrl.insertRouteTokens(kept + [word], into: route, at: route.count)
            (route, kept) = (read.route, read.unresolved)
            #expect(kept == (word == sid.procedureIdent ? [word] : []))
        }
        #expect(route.map(\.ident) == pasted.map(\.ident))

        let later = ctrl.appendRouteTokensWithCifp(["KSFO", exit, "KORD"], onto: []).updated
        for place in 0 ... later.count {
            let read = ctrl.insertRouteTokens([sid.procedureIdent], into: later, at: place)
            #expect(read.route.map(\.ident) == pasted.map(\.ident))
        }
    }

    @Test("A filed route keeps its changes at the ends of procedures")
    func changesAtTheEndsOfProcedures() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let star = try arrival(ctrl)
        let departures = ctrl.availableCifpProcedures(forAirport: "KEWR", kind: .sid)
        let sid = try #require(departures.first { !$0.enrouteOrFeederTransitions.isEmpty })
        let exit = try #require(sid.enrouteOrFeederTransitions.first).ident
        let text = "\(sid.procedureIdent) \(exit)/N0250F190 \(star.entry)/N0210A090 \(star.name)"
        let resolved = ctrl.resolveIcaoRouteToWaypoints(departure: "KEWR", routeRaw: text, destination: "KTEB")
        #expect(resolved.unresolved.isEmpty)
        #expect(resolved.waypoints.first { $0.ident == exit }?.speedLevelChange == "N0250F190")
        #expect(resolved.waypoints.first { $0.ident == star.entry }?.speedLevelChange == "N0210A090")
        #expect(FlightPlanRustBridge.formatIcaoRoute(waypoints: resolved.waypoints).routeRaw == text)
    }

    @Test("Radar vectors lead from a departure without a route to the next point")
    func radarVectorDeparture() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let database = try #require(ctrl.activeCifpDatabase)
        let found = ["KEWR", "KTEB", "KLGA", "KJFK", "KPHL", "KBOS", "KDCA", "KORD", "KATL", "KLAX"].lazy
            .flatMap { database.procedures(forAirport: $0, kind: .sid) }
            .first { $0.transitions.allSatisfy { database.legs(for: $0).allSatisfy { !$0.hasCoordinates } } }
        let sid = try #require(found)
        let result = ctrl.importExternalFlightPlan(textOrUrlString: "\(sid.airportIdent) \(sid.procedureIdent) SBJ MXE KTEB")
        #expect(result.isComplete)
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == [sid.airportIdent, "SBJ", "MXE", "KTEB"])
        #expect(ctrl.activeFlightPlanRecord?.plan.routeRaw == "\(sid.procedureIdent) SBJ MXE")

        ctrl.clearLoadedProcedure(kind: .sid)
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == [sid.airportIdent, "SBJ", "MXE", "KTEB"])
        #expect(ctrl.activeFlightPlanRecord?.plan.routeRaw.contains(sid.procedureIdent) == false)
    }

    @Test("A loaded arrival still starts where the pilot joins it after the plan is edited")
    func partialArrivalSurvivesAnEdit() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let star = try arrival(ctrl)
        let summary = try #require(
            ctrl.availableCifpProcedures(forAirport: "KTEB", kind: .star).first { $0.procedureIdent == star.name }
        )
        let database = try #require(ctrl.activeCifpDatabase)
        let all = database.assembleWaypoints(for: summary, enrouteOrFeederTransitionIdent: star.entry)
        try #require(all.count > 2)
        let joined = all[1].ident
        ctrl.setFlightPlanCodes(["KBOS", joined, "KTEB"])
        ctrl.applyCifpProcedure(
            summary, enrouteOrFeederTransitionIdent: star.entry, partialStartFixIdent: joined
        )
        let before = ctrl.flightPlanWaypoints.map(\.ident)
        #expect(before[1] == joined && !before.contains(star.entry))
        ctrl.applyFormAction(.setRoute("\(joined)/N0210A090 \(star.name)"))
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == before)
        #expect(ctrl.flightPlanWaypoints[1].speedLevelChange == "N0210A090")
    }
}
