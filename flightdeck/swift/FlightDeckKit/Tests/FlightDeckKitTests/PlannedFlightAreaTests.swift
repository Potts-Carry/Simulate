import Foundation
import Testing
@testable import FlightDeckKit

/// The planned flight as an area to keep data for.
@Suite("Area of the planned flight")
@MainActor
struct PlannedFlightAreaTests {
    private let folder: URL
    private let controller: FlightDeckController

    init() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("flight-area-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        controller = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: folder.path)
        controller.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
    }

    private func cleanUp() { try? FileManager.default.removeItem(at: folder) }

    @Test("It has the whole route, both airports and the alternates, and another alternate is another area")
    func routeAndAlternates() throws {
        defer { cleanUp() }
        controller.setFlightPlanCodes(["KEWR"])
        #expect(controller.plannedFlightArea == nil, "one place is no route")

        controller.setFlightPlanCodes(["KEWR", "KDOV"])
        let direct = try #require(controller.plannedFlightArea)
        #expect(direct.title == "KEWR → KDOV" && direct.untilS == nil, "without a time it stays")
        guard case .route(let places, let airports) = direct.place else {
            Issue.record("it has to be a route")
            return
        }
        #expect(places.count == 2 && airports == places)

        controller.applyFormAction(.setAlternate1("KILG"))
        let planned = try #require(controller.plannedFlightArea)
        guard case .route(_, let withAlternate) = planned.place else { return }
        #expect(withAlternate.count == 3 && Array(withAlternate.prefix(2)) == places)
        #expect(planned.id == direct.id && planned != direct)
    }

    @Test("With a planned time it ends two days after the flight")
    func end() throws {
        defer { cleanUp() }
        controller.setFlightPlanCodes(["KEWR", "KDOV"])
        controller.applyFormAction(
            .setLocalDeparture(dateMmddyyyy: "06/15/2041", hhmm: "1200", tzOffsetMinutes: 0, tzLabel: "UTC")
        )
        let departure = try #require(controller.planRequests[.active]?.departureUnix)
        let end = try #require(controller.plannedFlightArea?.untilS)
        #expect(end >= Double(departure) + 2 * 86_400 && end < Double(departure) + 3 * 86_400)

        controller.dataPackStore.realClock = { Date(timeIntervalSince1970: end + 1) }
        #expect(controller.plannedFlightArea?.untilS == nil, "else it would go as soon as it is added")
    }

    @Test("Surroundings are named after the airport, and standing still makes no other area")
    func surroundings() {
        defer { cleanUp() }
        let here = OfflineArea.surroundings(latitudeDeg: 40.69251, longitudeDeg: -74.16872, airport: "KEWR")
        #expect(here.title == "Around KEWR")
        #expect(here == .surroundings(latitudeDeg: 40.69349, longitudeDeg: -74.16901, airport: "KEWR"))
        #expect(OfflineArea.surroundings(latitudeDeg: 30, longitudeDeg: -40, airport: nil).title.hasPrefix("Around 30"))
    }
}
