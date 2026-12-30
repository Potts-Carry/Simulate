import Foundation
import QuartzCore
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Connext FPN/RP Receive State Machine")
struct ConnextPanelReceiveTests {
    private static func makeFpnRecord(kind: UInt8 = 0x0C, src: UInt8, body: String) -> Data {
        let payload = Array(body.utf8)
        let total = UInt16(8 + payload.count)
        return Data([
            0x01,
            UInt8(total & 0xff),
            UInt8((total >> 8) & 0xff),
            kind,
            src,
            0x50,
            0x00,
            0x10,
        ] + payload)
    }

    @Test("Populated FPN/RP after fragmented 0x04+0x08 traffic imports cleanly")
    func receivesRouteAfterFragmentedTraffic() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        #expect(!controller.getPlanFromPanel())

        // 0x04 + 0x08 traffic pair with embedded 0x01/0xD900/0x0C bytes inside binary body.
        var fragBody = [UInt8](repeating: 0, count: 63)
        fragBody[0] = 0x00
        fragBody[10] = 0x01
        fragBody[11] = 0x00
        fragBody[12] = 0xD9
        fragBody[13] = 0x0C
        let firstLen = UInt16(8 + 32)
        let secondLen = UInt16(8 + 31)
        var stream = Data([0x01, UInt8(firstLen & 0xff), UInt8(firstLen >> 8), 0x04, 0x02, 0x30, 0x00, 0x00] + fragBody.prefix(32))
        stream.append(Data([0x01, UInt8(secondLen & 0xff), UInt8(secondLen >> 8), 0x08, 0x02, 0x30, 0x00, 0x00] + fragBody.suffix(31)))
        stream.append(Self.makeFpnRecord(src: 0x02, body: "FPN/RP:F:KEWR,N40415W074101:F:SBJ,N40350W074445"))

        _ = controller.ingestConnextBytes(stream, nowMs: 1_000)
        controller.refreshPanelAndSurveillanceStatus()

        #expect(controller.flightPlanWaypoints.map(\.ident) == ["KEWR", "SBJ"])
        #expect(controller.panelSyncNote.hasPrefix("Imported 2 wpts from panel"))
    }

    @Test("Bare empty FPN/RP reports that the panel has no active flight plan")
    func reportsEmptyPanelRouteClearly() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        #expect(!controller.getPlanFromPanel())

        let emptyReply = Self.makeFpnRecord(src: 0x02, body: "FPN/RP")
        _ = controller.ingestConnextBytes(emptyReply, nowMs: 2_000)
        controller.refreshPanelAndSurveillanceStatus()

        #expect(controller.panelSyncNote == "Panel has no active flight plan.")
    }

    @Test("Direct-To-only src=0x10 FPN/RP imports target and reports it")
    func importsDirectToOnlyActiveLeg() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        #expect(!controller.getPlanFromPanel())

        let dtoReply = Self.makeFpnRecord(src: 0x10, body: "FPN/RP:OF:SBJ,N40350W074445")
        _ = controller.ingestConnextBytes(dtoReply, nowMs: 3_000)
        controller.refreshPanelAndSurveillanceStatus()

        #expect(controller.flightPlanWaypoints.map(\.ident) == ["SBJ"])
        #expect(controller.panelSyncNote.hasPrefix("Imported 1 wpts from panel"))
    }

    @Test("Expired panel route poll sets explicit no-reply note")
    func reportsTimeoutWhenPanelDoesNotReply() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        #expect(!controller.getPlanFromPanel())

        controller.pendingPanelImportDeadlineMediaTime = CACurrentMediaTime() - 1.0
        controller.refreshPanelAndSurveillanceStatus()

        #expect(controller.panelSyncNote == "Panel did not reply with a route.")
        #expect(controller.pendingPanelImportBaselineRx == nil)
    }

    @Test("autoSyncPanelRoute persists in UserDefaults and disables automatic panel-to-iPad import")
    func autoSyncPanelRoutePersistsAndGatesAutoImport() {
        let key = FlightDeckController.autoSyncPanelRouteDefaultsKey
        let prev = UserDefaults.standard.object(forKey: key)
        defer {
            if let prev {
                UserDefaults.standard.set(prev, forKey: key)
            } else {
                UserDefaults.standard.removeObject(forKey: key)
            }
        }

        let first = FlightDeckController(body: .earthWgs84Egm96)
        first.autoSyncPanelRoute = false
        #expect(UserDefaults.standard.object(forKey: key) as? Bool == false)

        let second = FlightDeckController(body: .earthWgs84Egm96)
        #expect(!second.autoSyncPanelRoute)
        let before = second.flightPlanWaypoints.map(\.ident)
        second.sourceMode = .connextLiveTcp
        let fpn = Self.makeFpnRecord(src: 0x02, body: "FPN/RP:F:KEWR,N40415W074101:F:SBJ,N40350W074445")
        _ = second.ingestConnextBytes(fpn, nowMs: 4_000)
        second.refreshPanelAndSurveillanceStatus()
        #expect(second.flightPlanWaypoints.map(\.ident) == before)
        #expect(before != ["KEWR", "SBJ"])

        // Manual Get from panel still works while auto-sync is off.
        #expect(second.getPlanFromPanel())
        #expect(second.flightPlanWaypoints.map(\.ident) == ["KEWR", "SBJ"])
    }

    @Test("ConnextDevWireLogger logs FPN/unknown/alt records, deduplicates repeats, and redacts auth secrets")
    func devWireLoggerCapturesDiagnosticsAndRedactsSecrets() throws {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let logURL = tempDir.appendingPathComponent("connext-dev.log")
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let logger = ConnextDevWireLogger(isEnabled: true, logFileURL: logURL)
        func frame(src: UInt8, svc: UInt8, sub: UInt16 = 0x0000, body: [UInt8]) -> Data {
            let total = UInt16(8 + body.count)
            return Data([
                0x01, UInt8(total & 0xff), UInt8((total >> 8) & 0xff),
                0x0C, src, svc, UInt8(sub & 0xff), UInt8((sub >> 8) & 0xff),
            ] + body)
        }

        // Auth secret (GRM_SALT) must be completely redacted.
        logger.recordOutbound([Array(frame(src: 0x01, svc: 0x00, body: Array("GRM_SALT_SECRET_HEX_1234".utf8)))])
        logger.recordInbound(frame(src: 0x03, svc: 0x00, body: [0xDE, 0xAD, 0xBE, 0xEF, 0x99]))

        // FPN/RP repeated identically should only log once, then log immediately when changed.
        let r1 = frame(src: 0x02, svc: 0x50, sub: 0x1000, body: Array("FPN/RP:F:KEWR,N40415W074101".utf8))
        let r2 = frame(src: 0x02, svc: 0x50, sub: 0x1000, body: Array("FPN/RP:F:KEWR,N40415W074101:F:SBJ,N40350W074445".utf8))
        logger.recordInbound(r1)
        logger.recordInbound(r1)
        logger.recordInbound(r2)

        // Unusual svc 0x22 alt record and unknown service 0x51 must be logged with hex+ascii.
        logger.recordInbound(frame(src: 0x02, svc: 0x22, sub: 0x0100, body: Array("ALT5000".utf8)))
        logger.recordInbound(frame(src: 0x05, svc: 0x51, sub: 0x0002, body: [0x11, 0x22, 0x41, 0x42]))

        let text = logger.exportText()
        #expect(!text.contains("GRM_SALT_SECRET"))
        #expect(!text.contains("deadbeef"))
        #expect(text.contains("<auth redacted>"))
        #expect(text.components(separatedBy: "ascii=\"FPN/RP:F:KEWR,N40415W074101\"").count == 2)
        #expect(text.contains("FPN/RP:F:KEWR,N40415W074101:F:SBJ,N40350W074445"))
        #expect(text.contains("ALT-OTHER"))
        #expect(text.contains("ALT5000"))
        #expect(text.contains("UNKNOWN-SVC"))
        #expect(text.contains("11224142"))
    }

    @Test("ConnextDevWireLogger is a complete no-op when disabled")
    func devWireLoggerNoOpsWhenDisabled() {
        let tempURL = FileManager.default.temporaryDirectory
            .appendingPathComponent("should-not-exist-\(UUID().uuidString).log")
        let logger = ConnextDevWireLogger(isEnabled: false, logFileURL: tempURL)
        logger.recordInbound(Self.makeFpnRecord(src: 0x02, body: "FPN/RP:F:KEWR,N40415W074101"))
        logger.recordOutbound([Array(Self.makeFpnRecord(src: 0x01, body: "FPN/RI:F:KEWR,N40415W074101"))])

        #expect(logger.recentEntries.isEmpty)
        #expect(logger.logFileURL == nil)
        #expect(!FileManager.default.fileExists(atPath: tempURL.path))
    }

    @Test("Along-track offset waypoint KHWV -3 (3 NM before KHWV) is preserved and labeled, not snapped onto KHWV")
    func preservesAndLabelsAlongTrackOffsetWaypoint() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        let fpn = Self.makeFpnRecord(
            src: 0x02,
            body: "FPN/RP:F:KISP,N40478W073060:F:KHWV,N40489W072559:F:KHWV,N40493W072520"
        )
        _ = controller.ingestConnextBytes(fpn, nowMs: 5_000)
        #expect(controller.getPlanFromPanel())
        #expect(controller.flightPlanWaypoints.count == 3)
        #expect(controller.flightPlanWaypoints[0].ident == "KISP")
        #expect(controller.flightPlanWaypoints[1].kind == .coordinate)
        #expect(controller.flightPlanWaypoints[1].ident == "KHWV -3")
        #expect(abs(controller.flightPlanWaypoints[1].latitudeDeg - 40.815) < 0.01)
        #expect(abs(controller.flightPlanWaypoints[1].longitudeDeg - (-72.9317)) < 0.01)
        #expect(controller.flightPlanWaypoints[2].ident == "KHWV")
        #expect(controller.flightPlanWaypoints[2].kind == .airport)
    }

    @Test("FIS-B dev wire log deduplicates alternating frames=1/2 empty uplinks per station and logs non-zero data")
    func fisbDevLogDeduplicatesEmptyAlternation() {
        let logger = ConnextDevWireLogger(isEnabled: true)
        func makeFisbRecord(count: UInt8, nonZeroByte: UInt8 = 0) -> Data {
            var body = [UInt8](repeating: 0, count: 1 + Int(count) * 432)
            body[0] = count
            // Station header matching live FAA ground station 40.8226, -74.5558.
            body[1] = 0x3A; body[2] = 0x0F; body[3] = 0x0B
            body[4] = 0x95; body[5] = 0xF7; body[6] = 0x10
            body[7] = 0xB2; body[8] = 0x80
            if nonZeroByte != 0 {
                body[10] = nonZeroByte
            }
            let total = UInt16(8 + body.count)
            return Data([
                0x01, UInt8(total & 0xff), UInt8((total >> 8) & 0xff),
                0x0C, 0x10, 0x30, 0x00, 0x00,
            ] + body)
        }
        logger.recordInbound(makeFisbRecord(count: 1))
        logger.recordInbound(makeFisbRecord(count: 2))
        logger.recordInbound(makeFisbRecord(count: 1))
        let emptyCount = logger.recentEntries.filter { $0.contains("FIS-B") }.count
        #expect(emptyCount == 1)

        logger.recordInbound(makeFisbRecord(count: 1, nonZeroByte: 0x42))
        let afterDataCount = logger.recentEntries.filter { $0.contains("FIS-B") }.count
        #expect(afterDataCount == 2)
        #expect(logger.recentEntries.last?.contains("data") == true)
    }
}
