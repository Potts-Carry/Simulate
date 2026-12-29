import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Airports whose NOTAMs a flight needs")
@MainActor
struct NoticeAirportsTests {
    private let folder: URL
    private let controller: FlightDeckController

    init() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("notice-airports-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        controller = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: folder.path)
        controller.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
    }

    private func cleanUp() { try? FileManager.default.removeItem(at: folder) }

    @Test("Those at both ends, and the alternates")
    func alternates() {
        defer { cleanUp() }
        controller.setFlightPlanCodes(["KEWR", "KDOV"])
        #expect(controller.noticeAirports == ["KEWR", "KDOV"])
        controller.applyFormAction(.setAlternate1("KILG"))
        controller.applyFormAction(.setAlternate2("KTTN"))
        #expect(controller.noticeAirports == ["KEWR", "KDOV", "KILG", "KTTN"])
    }

    @Test("A round trip names its airport once")
    func roundTrip() {
        defer { cleanUp() }
        controller.setFlightPlanCodes(["KEWR", "KDOV", "KEWR"])
        #expect(controller.noticeAirports == ["KEWR"])
    }

    @Test("With an approach it is the airport, and not the fix where the missed approach ends")
    func missedApproach() throws {
        defer { cleanUp() }
        controller.setFlightPlanCodes(["KEWR", "KDOV"])
        let hold = FlightPlanWaypoint(
            pointKey: "fix:HOLDD", ident: "HOLDD", kind: .fix, name: "HOLDD", latitudeDeg: 39.2, longitudeDeg: -75.6,
            procedureRoleTag: "MAHP", isMissedApproach: true
        )
        controller.applyFlightPlanAction(
            .setWaypoints(controller.flightPlanWaypoints + [hold], preferredActiveIndex: 1)
        )
        #expect(controller.flightPlanWaypoints.last?.ident == "HOLDD")
        #expect(controller.noticeAirports == ["KEWR", "KDOV"])
    }
}
