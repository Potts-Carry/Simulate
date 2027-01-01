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
        // A store of its own, because notices outlast the controller in its cache.
        controller = FlightDeckController(
            body: .earthWgs84Egm96, dataPackStore: AeroDataPackStore(storeDirectory: folder.appendingPathComponent("packs")),
            fplStoreBaseDir: folder.path
        )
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

    /// Answers `actions` as the services do when there is little to report.
    private func answer(_ actions: [NoticeSyncAction], at now: Int64) {
        for action in actions {
            switch action {
            case .fetchGraphicTfrIndex:
                controller.ingestGraphicTfrIndex(
                    #"[{"notam_id":"6/3491","facility":"ZMA","type":"SECURITY","mod_abs_time":"202612160158"}]"#, nowUtcS: now
                )
            case .fetchGraphicTfrDetails: break
            case let .fetchNmsLayers(key, _, _), let .fetchNmsFacility(key, _, _, _), let .fetchNmsCorridor(key, _, _, _, _),
                 let .fetchNmsPoint(key, _, _, _, _, _):
                controller.recordNmsNotModified(scopeKey: key, etag: nil, cursorUtc: nil, nowUtcS: now)
            }
        }
    }

    private func plan(isForFlight: Bool, at now: Int64) -> [NoticeSyncAction] {
        controller.planNoticeSync(authenticated: true, online: true, isForFlight: isForFlight, nowUtcS: now)
    }

    @Test("A flight's notices are asked for while the map shows none, and are as old as the oldest part")
    func ageOfAFlight() {
        defer { cleanUp() }
        let now = controller.noticeReferenceUnixS - 600
        controller.setTfrOverlayVisible(false)
        controller.setFlightPlanCodes(["KEWR", "KDOV"])
        controller.setBriefingOverlayVisible(false)
        answer(plan(isForFlight: false, at: now), at: now)
        #expect(controller.plannedFlightNotices == FlightNotices(notamsAsOfUtcS: nil, restrictionsAsOfUtcS: nil))

        answer(plan(isForFlight: true, at: now), at: now)
        #expect(controller.plannedFlightNotices == FlightNotices(notamsAsOfUtcS: now, restrictionsAsOfUtcS: now))

        controller.applyFormAction(.setAlternate1("KILG"))
        #expect(controller.plannedFlightNotices.notamsAsOfUtcS == nil, "those of the alternate are not here")
        answer(plan(isForFlight: true, at: now + 60), at: now + 60)
        let notices = controller.plannedFlightNotices
        #expect(notices.notamsAsOfUtcS == now && notices.asOfUtcS == now)
    }
}
