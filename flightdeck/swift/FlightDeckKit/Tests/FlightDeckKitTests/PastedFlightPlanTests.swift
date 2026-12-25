import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Speed, level and alternates of a pasted flight plan")
struct PastedFlightPlanTests {
    private func makeController() throws -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("pasted-plan-test-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let ctrl = FlightDeckController(body: .earthWgs84Egm96, fplStoreBaseDir: dir.path)
        ctrl.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        ctrl.setFlightPlanCodes(["KEWR", "SBJ", "KTEB"])
        _ = ctrl.applyFormAction(.setAlternate1("KACY"))
        return (ctrl, dir)
    }

    private func message(cruise: String, alternates: String = " KILG KTTN") -> String {
        """
        (FPL-N918SK-VG
        -C182/L-S/C
        -KEWR1530
        -\(cruise) DCT SBJ DCT MXE
        -KDOV0045\(alternates)
        -DOF/261224)
        """
    }

    @Test("They go into the plan as they were written", arguments: [
        ("N0140", "A060", 140.0, 6_000), ("M082", "F350", 472.32, 35_000), ("K0830", "S1130", 448.0, 37_073),
    ])
    func takenOver(_ speed: String, _ level: String, _ knots: Double, _ feet: Int) throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let result = ctrl.importExternalFlightPlan(textOrUrlString: message(cruise: speed + level))
        #expect(result.isComplete)
        #expect(result.message.hasSuffix(". Cruise \(speed) \(level). Alternate KILG, KTTN."), "\(result.message)")
        let plan = try #require(ctrl.authoritativePlanRecord?.plan)
        #expect(plan.cruisingSpeed.icaoString == speed && plan.cruisingLevel.icaoString == level)
        #expect(abs(ctrl.plannedCruiseKtas - knots) < 0.01 && ctrl.plannedCruiseAltitudeFt == feet)
        #expect([plan.alternate1, plan.alternate2].map { $0?.icaoString } == ["KILG", "KTTN"])
        #expect(plan.routeRaw == "SBJ MXE")

        // The time en route belongs to the speed of the message.
        let hours = ctrl.computeTotalDistanceNm(waypoints: ctrl.flightPlanWaypoints) / knots
        #expect(plan.totalEet == DurationHm(totalMinutes: UInt16((hours * 60).rounded())))
    }

    @Test("A level of VFR stays one")
    func levelVfr() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        _ = ctrl.importExternalFlightPlan(textOrUrlString: message(cruise: "N0115VFR"))
        #expect(ctrl.authoritativePlanRecord?.plan.cruisingLevel == .vfr)
        #expect(ctrl.plannedCruiseKtas == 115)
    }

    @Test("One undo takes back the route and all of them, and one redo brings them again")
    func oneStep() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let before = try #require(ctrl.authoritativePlanRecord?.plan)
        _ = ctrl.importExternalFlightPlan(textOrUrlString: message(cruise: "M082F350"))
        let after = try #require(ctrl.authoritativePlanRecord?.plan)
        #expect(ctrl.undoFlightPlanEdit())
        #expect(ctrl.authoritativePlanRecord?.plan == before)
        #expect(ctrl.redoFlightPlanEdit())
        #expect(ctrl.authoritativePlanRecord?.plan == after)
    }

    @Test("A route alone changes only what it says")
    func routeAlone() throws {
        let (ctrl, dir) = try makeController()
        defer { try? FileManager.default.removeItem(at: dir) }
        let written = { () -> String in
            guard let plan = ctrl.authoritativePlanRecord?.plan else { return "" }
            return plan.cruisingSpeed.icaoString + plan.cruisingLevel.icaoString
        }
        let planned = written()
        _ = ctrl.importExternalFlightPlan(textOrUrlString: "KEWR SBJ MXE KDOV")
        #expect(written() == planned)
        let result = ctrl.importExternalFlightPlan(textOrUrlString: "KEWR N0115A055 SBJ KDOV")
        #expect(result.isComplete && result.message.hasSuffix(". Cruise N0115 A055."), "\(result.message)")
        #expect(written() == "N0115A055")
        #expect(ctrl.authoritativePlanRecord?.plan.alternate1?.icaoString == "KACY")

        // A message says which alternates there are, so none is an answer, too.
        _ = ctrl.importExternalFlightPlan(textOrUrlString: message(cruise: "N0115A055", alternates: ""))
        #expect(ctrl.authoritativePlanRecord?.plan.alternate1 == nil)
    }
}
