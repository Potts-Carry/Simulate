@testable import FlightDeckKit
import Foundation
import Testing

/// The points of the app reach the rules in Rust, for the form and for every request.
@MainActor
@Suite("Filing near the DC FRZ")
struct DcFrzFilingTests {
    private static let now: Int64 = 1_797_000_000

    private final class Desk {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("dc-frz-\(UUID().uuidString)", isDirectory: true)
        let controller: FlightDeckController

        @MainActor
        init() throws {
            let store = AeroDataPackStore(storeDirectory: directory.appendingPathComponent("packs"))
            let nasr = try #require(store.installedPacks.first { $0.authority == .faaNasrWaypoints })
            store.setReferenceUtcOverride(nasr.effectiveFromUtc.addingTimeInterval(86_400))
            controller = FlightDeckController(
                body: .earthWgs84Egm96, dataPackStore: store, fplStoreBaseDir: directory.path
            )
            controller.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        }

        deinit { try? FileManager.default.removeItem(at: directory) }
    }

    private func record(_ from: String, _ route: String, _ to: String, level: CruisingLevel) throws -> FlightPlanRecord {
        let user = "test-pilot"
        let pilot = PilotProfile(
            userId: user, contact: PilotContact(fullName: "Jane Pilot", phone: "5550100", homeBase: "KRIC")
        )
        let aircraft = UserVehicle(
            id: "v-frz", ownerUserId: user, displayName: "C172", isDefault: true,
            identity: VehicleIdentity(registration: "N172SP"),
            sar: SurvivalAndAppearance(colorAndMarkings: "WHITE:BLUE")
        )
        var record = try FplBridge.draftFromProfile(
            planId: UUID().uuidString, userId: user, vehicle: aircraft, pilot: pilot, nowUnix: Self.now
        )
        record.plan.departure = .airportIdentifier(from)
        record.plan.destination = .airportIdentifier(to)
        record.plan.routeRaw = route
        record.plan.cruisingLevel = level
        record.plan.departureSchedule = DepartureSchedule(
            departureUtcUnix: Self.now + 3 * 3_600, tzOffsetMinutes: 0, tzLabel: "UTC"
        )
        record.plan.totalEet = DurationHm(totalMinutes: 60)
        record.plan.supplementary.fuelEndurance = DurationHm(totalMinutes: 240)
        record.plan.supplementary.personsOnBoard = "2"
        return record
    }

    private func refusal(of record: FlightPlanRecord, _ controller: FlightDeckController) throws -> String? {
        do {
            _ = try FplBridge.prepareWireRequest(
                command: .file(record: record), authGate: controller.authSessionGate,
                geometry: controller.routeGeometry(of: record), nowUnix: Self.now
            )
            return nil
        } catch let FplBridgeError.rust(_, message) {
            return message
        }
    }

    @Test("A leg across the zone is found from the airports at its ends")
    func crossing() throws {
        let desk = try Desk()
        let low = try record("KIAD", "DCT", "KBWI", level: .altitudeHundredsFt(60))
        let form = try desk.controller.planForm(of: low, nowUnix: Self.now)
        let filing = try #require(form.dcFrz)
        #expect(filing.unit == nil)
        #expect(form.capability(for: "file")?.refused == true)
        #expect(try refusal(of: low, desk.controller)?.contains("Route around it") == true)

        for (route, level) in [("DCT", CruisingLevel.flightLevel(240)), ("MRB", .altitudeHundredsFt(60))] {
            let clear = try record("KIAD", route, "KBWI", level: level)
            let form = try desk.controller.planForm(of: clear, nowUnix: Self.now)
            #expect(form.dcFrz == nil)
            #expect(form.capability(for: "file")?.enabled == true, "\(form.issues)")
            #expect(try refusal(of: clear, desk.controller) == nil)
        }
    }

    @Test("A flight into the zone is filed by phone, and the pilot's note follows the plan")
    func byPhone() throws {
        let desk = try Desk()
        let plan = try record("KRIC", "DCT", "KCGS", level: .altitudeHundredsFt(30))
        var form = try desk.controller.planForm(of: plan, nowUnix: Self.now)
        let unit = try #require(form.dcFrz?.unit)
        #expect(unit.step == .notStarted)
        #expect(unit.mail.body.hasPrefix("(FPL-N172SP-"))
        #expect(!unit.mail.body.contains("Jane"))
        #expect(URL(string: unit.mail.url)?.scheme == "mailto")
        #expect(URL(string: unit.call.url)?.scheme == "tel")
        #expect(URL(string: form.dcFrz?.notice.url ?? "")?.host() == "www.faa.gov")
        #expect(try refusal(of: plan, desk.controller)?.contains(unit.call.number) == true)

        form = try desk.controller.planForm(form, after: .confirmDcFrzCall, nowUnix: Self.now)
        #expect(form.dcFrz?.unit?.step == .confirmed)
        #expect(form.dcFrz?.headline != nil)
        #expect(form.record.filing == .draft)

        try desk.controller.saveFlightPlanRecord(form.record)
        let stored = try #require(desk.controller.flightPlanRecords.first { $0.id == plan.id })
        #expect(stored.dcFrzCall == form.record.dcFrzCall)
        #expect(stored.dcFrzCall != nil)

        form = try desk.controller.planForm(form, after: .setRoute("OTT"), nowUnix: Self.now)
        #expect(form.dcFrz?.unit?.step == .changed)

        desk.controller.activateFlightPlanRecord(form.record)
        #expect(desk.controller.copyOpenFlightPlan(nowUnix: Self.now)?.dcFrzCall == nil)
    }

    @Test("An edit is measured with its own route")
    func editedRoute() throws {
        let desk = try Desk()
        let around = try record("KIAD", "MRB", "KBWI", level: .altitudeHundredsFt(60))
        desk.controller.activateFlightPlanRecord(around)
        let across = desk.controller.applyFormAction(.setRoute("DCT"), nowUnix: Self.now)
        #expect(across?.dcFrz != nil)
        let back = desk.controller.applyFormAction(.setRoute("MRB"), nowUnix: Self.now)
        #expect(back != nil && back?.dcFrz == nil)
    }

    @Test("No plan goes out without its route")
    func withoutRoute() throws {
        let desk = try Desk()
        let plan = try record("KIAD", "MRB", "KBWI", level: .altitudeHundredsFt(60))
        #expect(throws: FplBridgeError.self) {
            _ = try FplBridge.prepareWireRequest(
                command: .file(record: plan), authGate: desk.controller.authSessionGate, geometry: nil,
                nowUnix: Self.now
            )
        }
    }
}
