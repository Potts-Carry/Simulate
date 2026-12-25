import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Amendments and clearances pasted as text")
struct AtcAmendmentTests {
    private func makeController(_ codes: [String]) throws -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("atc-amendment-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ctrl = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: dir.path)
        ctrl.setFlightPlanCodes(codes)
        return (ctrl, dir)
    }

    @Test("The standby note tells the pilot the first altitude and every word that was not read")
    func theNoteTellsWhatTheRouteDoesNot() throws {
        let (ctrl, dir) = try makeController(["KEWR", "SBJ", "KDOV"])
        defer { try? FileManager.default.removeItem(at: dir) }
        let active = try #require(ctrl.authoritativePlanRecord?.plan)

        let reading = try ctrl.stageAtcAmendment(
            "Cleared to KILG airport via direct SBJ. Climb and maintain 3,000, expect 7,000. Squawk 4321. Goodday"
        )

        #expect(reading.amendment.initialLevel == .altitudeHundredsFt(30))
        #expect(reading.amendment.unread == ["GOODDAY"])
        let standby = try #require(ctrl.authoritativePlanRecord?.standby)
        #expect(standby.plan.destination?.icaoString == "KILG")
        #expect(standby.plan.cruisingLevel == .altitudeHundredsFt(70))
        #expect(standby.source == .atcAmendment)
        let note = try #require(standby.note)
        #expect(note.contains("Maintain 3,000 ft at first"))
        #expect(note.contains("Not read: GOODDAY"))
        #expect(ctrl.authoritativePlanRecord?.plan == active)
        #expect(ctrl.activeFplEditingSlot == .standby)
        #expect(ctrl.showStandbyOnMap)
    }

    @Test("Text that amends nothing leaves the standby route as it was")
    func nothingToAmend() throws {
        let (ctrl, dir) = try makeController(["KEWR", "SBJ", "KDOV"])
        defer { try? FileManager.default.removeItem(at: dir) }
        #expect(throws: FplBridgeError.self) { try ctrl.stageAtcAmendment("Squawk 4321") }
        #expect(ctrl.authoritativePlanRecord?.standby == nil)
    }

    @Test("A clearance to a point along a filed airway keeps the airway from there")
    func joinsTheFiledAirway() throws {
        let (ctrl, dir) = try makeController(["KEWR", "KDOV"])
        defer { try? FileManager.default.removeItem(at: dir) }
        let database = try #require(ctrl.activeCifpDatabase)
        let along = try #require(database.expandAirway(routeIdent: "V3", from: "SBJ", to: "MXE", includeEntry: true))
        let middle = try #require(along.dropFirst().dropLast().first).ident
        var record = try #require(ctrl.authoritativePlanRecord)
        record.plan.routeRaw = "SBJ V3 MXE"

        let text = "Proceed direct \(middle), rest of route unchanged"
        let joined = try ctrl.atcAmendment(in: text, for: record).reading
        #expect(joined.plan.routeRaw == "DCT \(middle) V3 MXE")
        #expect(joined.amendment.remarks.isEmpty)
        let without = try FplBridge.readAtcAmendment(text, for: record)
        #expect(without.plan.routeRaw != joined.plan.routeRaw)
        #expect(without.note.contains("\(middle) was not found on the filed route"))
    }
}
