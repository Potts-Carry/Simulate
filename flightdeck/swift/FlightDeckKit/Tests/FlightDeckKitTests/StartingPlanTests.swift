@testable import FlightDeckKit
import Foundation
import Testing

/// The app opens with the plan the pilot left, and never invents one.
@MainActor
@Suite("Starting plan")
struct StartingPlanTests {
    private final class Device {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let defaultsName = "starting-plan.\(UUID().uuidString)"

        deinit {
            try? FileManager.default.removeItem(at: directory)
            UserDefaults().removePersistentDomain(forName: defaultsName)
        }

        @MainActor
        func launch() throws -> FlightDeckController {
            let defaults = try #require(UserDefaults(suiteName: defaultsName))
            return FlightDeckController(
                body: .earthWgs84Egm96,
                dataPackStore: AeroDataPackStore(storeDirectory: directory),
                fleetStore: AircraftFleetStore(defaults: defaults, storageKey: "fleet"),
                briefingSettingsStore: BriefingSettingsStore(defaults: defaults),
                routeSnapshotStore: RouteSnapshotStore(defaults: defaults, storageKey: "route"),
                startingPlan: .lastUsed
            )
        }
    }

    private func filed(_ draft: FlightPlanRecord, status: FilingStatus) throws -> FlightPlanRecord {
        var record = draft
        record.filing = .filed(FiledPlanMeta(
            providerPlanId: "1", status: status, filedRules: draft.plan.flightRules, artccGroup: .standard,
            atcControlled: false, sarActive: false, filedAtUnix: 1_780_000_000, serverVersion: 1,
            lastSyncedSnapshot: draft.plan
        ))
        return record
    }

    @Test("A first launch has no plan and stores none")
    func firstLaunch() throws {
        let controller = try Device().launch()
        #expect(controller.flightPlanWaypoints.isEmpty)
        #expect(controller.flightPlanRecords.isEmpty)
    }

    @Test("The open plan is there again after a relaunch, and is not stored twice")
    func relaunch() throws {
        let device = Device()
        let first = try device.launch()
        first.setFlightPlanCodes(["KDCA", "KORF"])
        let plan = try #require(first.activeFlightPlanRecord)
        for _ in 0 ..< 2 {
            let next = try device.launch()
            #expect(next.activeFlightPlanRecord?.id == plan.id)
            #expect(next.flightPlanWaypoints.map(\.ident) == ["KDCA", "KORF"])
            #expect(next.flightPlanRecords.count == 1)
        }
    }

    @Test("A plan whose flight is over is not opened again")
    func finishedFlight() throws {
        let device = Device()
        let first = try device.launch()
        first.setFlightPlanCodes(["KDCA", "KORF"])
        let plan = try filed(#require(first.activeFlightPlanRecord), status: .closed)
        first.activateFlightPlanRecord(plan)
        let next = try device.launch()
        #expect(next.flightPlanWaypoints.isEmpty)
        #expect(next.flightPlanRecords.map(\.id) == [plan.id])
    }

    @Test("A visit to the Moon leaves the plan as it was")
    func otherBody() throws {
        let device = Device()
        let controller = try device.launch()
        controller.setFlightPlanCodes(["KDCA", "KORF"])
        let plan = try #require(controller.activeFlightPlanRecord)
        controller.setPrimaryBody(.moon)
        controller.setPrimaryBody(.earth)
        #expect(controller.activeFlightPlanRecord == plan)
        #expect(controller.flightPlanWaypoints.map(\.ident) == ["KDCA", "KORF"])
    }

    @Test("Removing drafts keeps the open plan and filed ones")
    func removeDrafts() throws {
        let device = Device()
        let controller = try device.launch()
        controller.setFlightPlanCodes(["KDCA", "KORF"])
        let open = try #require(controller.activeFlightPlanRecord)
        try controller.saveFlightPlanRecord(controller.createFlightPlanDraftFromActiveRoute())
        let filed = try filed(controller.createFlightPlanDraftFromActiveRoute(), status: .proposed)
        try controller.saveFlightPlanRecord(filed)
        #expect(controller.otherDrafts.count == 1)
        try controller.removeOtherDrafts()
        #expect(Set(controller.flightPlanRecords.map(\.id)) == [open.id, filed.id])
    }

    @Test("A new plan starts empty and leaves the filed one as it was")
    func newPlan() throws {
        let controller = try Device().launch()
        controller.setFlightPlanCodes(["KDCA", "KORF"])
        let plan = try filed(#require(controller.activeFlightPlanRecord), status: .proposed)
        controller.activateFlightPlanRecord(plan)
        controller.startNewFlightPlan()
        #expect(controller.activeFlightPlanRecord == nil)
        #expect(controller.flightPlanWaypoints.isEmpty)
        controller.setFlightPlanCodes(["KDCA", "KORF"])
        let new = try #require(controller.activeFlightPlanRecord)
        #expect(new.id != plan.id)
        #expect(new.filing == .draft)
        #expect(controller.flightPlanRecords.first { $0.id == plan.id } == plan)
    }

    @Test("A copy of a filed plan is a draft without a departure time")
    func copyPlan() throws {
        let controller = try Device().launch()
        controller.setFlightPlanCodes(["KDCA", "KORF"])
        var plan = try filed(#require(controller.activeFlightPlanRecord), status: .proposed)
        plan.plan.departureSchedule.departureUtcUnix = 1_798_000_000
        plan.plan.field18.dof = "261223"
        controller.activateFlightPlanRecord(plan)
        controller.copyOpenFlightPlan()
        let copy = try #require(controller.activeFlightPlanRecord)
        #expect(copy.id != plan.id)
        #expect(copy.filing == .draft)
        #expect(copy.plan.departureSchedule.departureUtcUnix == nil)
        #expect(copy.plan.field18.dof == nil)
        #expect(copy.plan.cruisingLevel == plan.plan.cruisingLevel)
        #expect(controller.flightPlanWaypoints.map(\.ident) == ["KDCA", "KORF"])
        #expect(controller.flightPlanRecords.count == 2)
    }

    @Test("Removing the open plan closes it, and later edits do not bring it back")
    func removeOpenPlan() throws {
        let device = Device()
        let controller = try device.launch()
        controller.setFlightPlanCodes(["KDCA", "KORF"])
        let removed = try #require(controller.activeFlightPlanRecord)
        try controller.removeFlightPlanRecord(id: removed.id)
        #expect(controller.activeFlightPlanRecord == nil)
        #expect(controller.flightPlanWaypoints.isEmpty)
        #expect(!controller.undoFlightPlanEdit())
        #expect(try device.launch().flightPlanWaypoints.isEmpty)
        controller.setFlightPlanCodes(["KBOS", "KACK"])
        #expect(controller.flightPlanRecords.count == 1)
        #expect(controller.flightPlanRecords.first?.id != removed.id)
    }
}
