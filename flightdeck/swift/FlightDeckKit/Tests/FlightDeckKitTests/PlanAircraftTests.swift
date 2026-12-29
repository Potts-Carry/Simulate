import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Aircraft of a plan")
@MainActor
struct PlanAircraftTests {
    @Test("Choosing an aircraft for a draft puts it into the plan, and one undo takes it back")
    func choosing() throws {
        try withPlan { controller, first in
            var second = aircraft("N560XL", type: "C56X", colors: "W:R")
            second.performance.cruiseSpeed = .knots(430)
            try controller.upsertUserVehicle(second)
            #expect(controller.plannedAircraft.id == first.id, "saving an aircraft plans nothing with it")

            controller.planFlight(with: second)
            let plan = try #require(controller.authoritativePlanRecord)
            #expect(plan.aircraftId == second.id)
            #expect(plan.plan.aircraftId == .registration("N560XL"))
            #expect(plan.plan.aircraftType == second.identity.aircraftType)
            #expect(plan.plan.supplementary.colorAndMarkings == "W:R")
            #expect(controller.plannedCruiseKtas == 430)

            controller.undoFlightPlanEdit()
            #expect(controller.authoritativePlanRecord?.aircraftId == first.id)
            #expect(controller.plannedAircraft.id == first.id)
            #expect(controller.selectedUserVehicle.id == first.id)
        }
    }

    @Test("The first saved aircraft goes into a plan that was made without one")
    func firstAircraft() throws {
        try withController { controller in
            let blank = try controller.createFlightPlanDraftFromActiveRoute()
            controller.commitAuthoritativePlan(blank, recordUndo: false)
            let saved = aircraft("N918SK", type: "C182", colors: "W:B")
            try controller.upsertUserVehicle(saved)
            let plan = try #require(controller.authoritativePlanRecord)
            #expect(plan.aircraftId == saved.id)
            #expect(plan.plan.aircraftId == .registration("N918SK"))
            #expect(plan.plan.supplementary.colorAndMarkings == "W:B")
        }
    }

    @Test("A filed plan stays with the aircraft it was filed for")
    func filed() throws {
        try withPlan { controller, first in
            var record = try #require(controller.authoritativePlanRecord)
            record.filing = .filed(FiledPlanMeta(
                providerPlanId: "FP-1", status: .proposed, filedRules: .vfr, artccGroup: .standard,
                atcControlled: false, sarActive: false, filedAtUnix: 1_796_000_000, serverVersion: 1,
                lastSyncedSnapshot: record.plan
            ))
            controller.commitAuthoritativePlan(record, recordUndo: false)
            let second = aircraft("N560XL", type: "C56X", colors: "W:R")
            try controller.upsertUserVehicle(second)
            #expect(!controller.canChangePlannedAircraft)
            controller.planFlight(with: second)
            #expect(controller.authoritativePlanRecord?.plan == record.plan)
            #expect(controller.plannedAircraft.id == first.id)
        }
    }

    private func aircraft(_ registration: String, type: String, colors: String) -> UserVehicle {
        var vehicle = UserVehicle(
            id: UUID().uuidString, ownerUserId: "local-draft-user", displayName: "", isDefault: false,
            identity: VehicleIdentity(registration: registration, aircraftType: .icao(type))
        )
        vehicle.sar.colorAndMarkings = colors
        return vehicle
    }

    /// Runs `body` with an open draft and its saved aircraft.
    private func withPlan(_ body: (FlightDeckController, UserVehicle) throws -> Void) throws {
        try withController { controller in
            let first = aircraft("N918SK", type: "C182", colors: "W:B")
            try controller.upsertUserVehicle(first)
            let record = try controller.createFlightPlanDraftFromActiveRoute()
            controller.commitAuthoritativePlan(record, recordUndo: false)
            try body(controller, first)
        }
    }

    private func withController(_ body: (FlightDeckController) throws -> Void) throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory) }
        let suite = "plan-aircraft-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        try body(FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: AeroDataPackStore(storeDirectory: directory.appendingPathComponent("packs")),
            fleetStore: AircraftFleetStore(defaults: defaults),
            fplStoreBaseDir: directory.appendingPathComponent("plans").path
        ))
    }
}
