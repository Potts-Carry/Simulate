import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Grid references and points on a radial in routes")
struct RouteWordsTests {
    private func makeController() throws -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("route-words-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ctrl = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: dir.path)
        ctrl.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        return (ctrl, dir)
    }

    @Test("A pasted route holds no grid reference, and is not sent without it", arguments: [
        "13TDE180020", "13TDE559748", "B AL 180 020", "13T DE 180 020", "BAL1218020020",
    ])
    func pastedGridReference(_ reference: String) throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let result = ctrl.importExternalFlightPlan(textOrUrlString: "KEWR \(reference) KTEB")
        #expect(result.unresolvedTokens == [reference])
        #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["KEWR", "KTEB"])
        #expect(result.message.contains("\(reference) is an MGRS reference"))
        #expect(!result.isComplete)
        #expect(ctrl.sendImportedPlanToPanel(result).isEmpty)
        ctrl.refreshPanelAndSurveillanceStatus()
        #expect(ctrl.panelStatus.panelLastTxFpnRaw.isEmpty)
    }

    @Test("A point on a radial is never read as a place near a pole")
    func pointOnARadialKeepsItsStation() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let known = ctrl.importExternalFlightPlan(textOrUrlString: "KEWR BAL180020 KTEB")
        #expect(known.isComplete)
        let point = try #require(ctrl.flightPlanWaypoints.first { $0.ident == "BAL180020" })
        #expect(point.region == "FRD")
        #expect(abs(point.latitudeDeg - 38.84) < 0.05)

        for unknown in ["BAL12180020", "QQQ180020"] {
            for typed in [false, true] {
                let words = ["KEWR", unknown, "KTEB"]
                let read = ctrl.appendRouteTokensWithCifp(words, from: typed ? .typed : .flightPlan, onto: [])
                #expect(read.unresolved == [unknown])
                #expect(read.updated.map(\.ident) == ["KEWR", "KTEB"])
            }
            #expect(!ctrl.searchNavigationPoints(unknown).contains { $0.kind == .coordinate })
        }
    }

    @Test("A grid reference typed into a route becomes a position that ICAO text can hold")
    func typedGridReference() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let read = ctrl.appendRouteTokensWithCifp(["KEWR", "13TDE180020", "KTEB"], onto: [])
        #expect(read.unresolved.isEmpty)
        ctrl.replaceFlightPlanWaypoints(read.updated)
        let route = try #require(ctrl.authoritativePlanRecord?.plan.routeRaw)
        #expect(!route.contains("13TDE"))
        #expect(try FplBridge.parseIcaoRoute(route).valid)

        let record = try #require(ctrl.authoritativePlanRecord)
        ctrl.commitAuthoritativePlan(record)
        let compiled = try #require(ctrl.compiledRoute(for: .active))
        #expect(compiled.unresolvedTokens.isEmpty)
        #expect(compiled.waypoints.count == 3)
        #expect(abs(compiled.waypoints[1].latitudeDeg - read.updated[1].latitudeDeg) < 0.02)

        let spaced = ctrl.appendRouteTokensWithCifp(["KEWR", "13T", "DE", "180", "020"], onto: [])
        #expect(spaced.unresolved == ["13T DE 180 020"])
        #expect(ctrl.searchNavigationPoints("13T DE 180 020").first?.kind == .coordinate)
    }

    @Test("The panel gets the position of every point that has one")
    func panelGetsPositions() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let read = ctrl.appendRouteTokensWithCifp(["KEWR", "13TDE559748", "BAL180020", "KTEB"], onto: [])
        ctrl.replaceFlightPlanWaypoints(read.updated)
        let result = ExternalFlightPlanImportResult(
            succeeded: true, formatLabel: "Text", routeName: "", waypointCount: 4, message: ""
        )
        #expect(!ctrl.sendImportedPlanToPanel(result).isEmpty)
        ctrl.refreshPanelAndSurveillanceStatus()
        let sent = ctrl.panelStatus.panelLastTxFpnRaw
        #expect(sent.contains(":F:N40254W105312"))
        #expect(sent.contains(":F:N38506W076348"))
    }

    @Test("The cruising speed and level at the start of a pasted route are no missing point")
    func leadingSpeedAndLevel() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        for text in ["N0110A045 KEWR SBJ KTEB", "KEWR N0110A045 SBJ KTEB"] {
            let result = ctrl.importExternalFlightPlan(textOrUrlString: text)
            #expect(result.isComplete, "\(result.unresolvedTokens)")
            #expect(ctrl.flightPlanWaypoints.map(\.ident) == ["KEWR", "SBJ", "KTEB"])
        }
    }

    @Test("An amendment keeps a grid reference out of the route and of the departure")
    func amendmentWithGridReference() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        ctrl.setFlightPlanCodes(["KEWR", "KTEB"])
        ctrl.stageStandbyRoute(
            departure: "13TDE559748", routeRaw: "SBJ 13TDE180020 BAL12180020 BAL180020", destination: "40.58/-74.70"
        )
        let standby = try #require(ctrl.compiledRoute(for: .standby))
        #expect(standby.unresolvedTokens == ["13TDE559748", "13TDE180020", "BAL12180020"])
        #expect(standby.waypoints.map(\.ident) == ["SBJ", "BAL180020", "4035N07442W"])
        #expect(ctrl.activeFlightPlanRecord?.standby?.plan.destination == .latLon("4035N07442W"))
    }
}
