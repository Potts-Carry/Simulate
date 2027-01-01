import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Aircraft colors")
@MainActor
struct AircraftColorsTests {
    @Test("A field shows only what a flight plan can carry, and says what it means")
    func typing() {
        let codes = AircraftColors(typed: "w;b, bk!")
        #expect(codes.text == "W:B:BK")
        #expect(codes.meaning == "White, blue, black")
        #expect(AircraftColors(typed: "light ").text == "LIGHT ")
        #expect(AircraftColors(typed: "").meaning == nil)
    }

    @Test("A repainted aircraft repaints its draft, and the draft its aircraft")
    func oneValueInBothPlaces() throws {
        try withPlan { controller, aircraft in
            var repainted = aircraft
            repainted.sar.colorAndMarkings = "R"
            try controller.upsertUserVehicle(repainted)
            #expect(planColors(controller) == "R")

            _ = controller.applyFormAction(.setAircraftColor("w;bk"))
            try controller.saveAircraftColors(of: #require(controller.authoritativePlanRecord))
            #expect(controller.userVehicles.first { $0.id == aircraft.id }?.sar.colorAndMarkings == "W:BK")
            #expect(planColors(controller) == "W:BK")
        }
    }

    @Test("A filed plan keeps the colors that were filed, and another aircraft changes no plan")
    func otherPlansStay() throws {
        try withPlan { controller, aircraft in
            let before = planColors(controller)
            var other = aircraft
            other.id = UUID().uuidString
            other.sar.colorAndMarkings = "Y"
            try controller.upsertUserVehicle(other)
            #expect(planColors(controller) == before)

            var record = try #require(controller.authoritativePlanRecord)
            var repainted = aircraft
            repainted.sar.colorAndMarkings = "R"
            try controller.upsertUserVehicle(repainted)
            record.plan.supplementary.colorAndMarkings = "W"
            #expect(controller.aircraftColorChange(for: record) != nil)
            record.filing = .filed(FiledPlanMeta(
                providerPlanId: "FP-1", status: .proposed, filedRules: .vfr, artccGroup: .standard,
                atcControlled: false, sarActive: false, filedAtUnix: 1_796_000_000, serverVersion: 1,
                lastSyncedSnapshot: record.plan
            ))
            #expect(controller.aircraftColorChange(for: record) == nil)
        }
    }

    private func planColors(_ controller: FlightDeckController) -> String? {
        controller.authoritativePlanRecord?.plan.supplementary.colorAndMarkings
    }

    /// Runs `body` with an open draft and its saved aircraft.
    private func withPlan(_ body: (FlightDeckController, UserVehicle) throws -> Void) throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory) }
        let controller = FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: AeroDataPackStore(storeDirectory: directory.appendingPathComponent("packs")),
            fplStoreBaseDir: directory.appendingPathComponent("plans").path
        )
        let record = try controller.ensureActiveFlightPlanRecord()
        controller.commitAuthoritativePlan(record, recordUndo: false)
        try body(controller, #require(controller.userVehicles.first { $0.id == record.aircraftId }))
    }
}
