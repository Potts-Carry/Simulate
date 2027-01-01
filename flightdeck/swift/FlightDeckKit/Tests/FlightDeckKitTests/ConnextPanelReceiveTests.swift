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

        #expect(controller.panelSyncNote == "Panel has no flight plan")
    }

    @Test("Direct-To-only src=0x10 FPN/RP imports target and reports it")
    func importsDirectToOnlyActiveLeg() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.clearFlightPlan()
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

        let logger = ConnextDevWireLogger(access: .fixture, isEnabled: true, logFileURL: logURL)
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
        let logger = ConnextDevWireLogger(access: .fixture, isEnabled: true)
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

    @Test("Raw capture TSV records AHRS/FIS-B/Traffic/Baro/FPL, logs FIS-B product ID, and zeroes auth secrets")
    func rawCaptureWritesTsvAndZeroesAuthSecrets() async throws {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let logURL = tempDir.appendingPathComponent("connext-dev.log")
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let logger = ConnextDevWireLogger(
            access: .fixture, isEnabled: true,
            logFileURL: logURL,
            rawCaptureDirectoryURL: tempDir,
            rawCaptureEnabled: true
        )

        func makeDataFrame(src: UInt8, svc: UInt8, sub: UInt16 = 0x0000, body: [UInt8]) -> Data {
            let total = UInt16(8 + body.count)
            return Data([
                0x01, UInt8(total & 0xff), UInt8((total >> 8) & 0xff),
                0x0C, src, svc, UInt8(sub & 0xff), UInt8((sub >> 8) & 0xff),
            ] + body)
        }

        // Auth frames (src=0x01 outbound, src=0x03 inbound) must have payload bytes zeroed.
        let secretOut = Array("SUPER_SECRET_SALT!".utf8)
        let secretIn: [UInt8] = [0xDE, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE, 0xBA, 0xBE]
        logger.recordOutbound([Array(makeDataFrame(src: 0x01, svc: 0x00, body: secretOut))])
        logger.recordInbound(makeDataFrame(src: 0x03, svc: 0x00, body: secretIn))

        // AHRS (0x21), Baro (0x22), Traffic (0x30/0x02), FPL (0x50).
        logger.recordInbound(makeDataFrame(src: 0x00, svc: 0x21, body: [0x03, 0x64, 0x3F, 0x10] + [UInt8](repeating: 0x01, count: 12)))
        logger.recordInbound(makeDataFrame(src: 0x00, svc: 0x22, body: [0x00, 0x00, 0x48, 0x43]))
        logger.recordInbound(makeDataFrame(src: 0x02, svc: 0x30, body: [UInt8](repeating: 0x05, count: 32)))
        logger.recordOutbound([Array(makeDataFrame(src: 0x01, svc: 0x50, sub: 0x1000, body: Array("FPN/RI:F:KEWR,N40415W074101".utf8)))])

        // FIS-B 432-byte uplink carrying unsegmented APDU with Product ID 413 (METAR).
        var fisbBody = [UInt8](repeating: 0, count: 1 + 432)
        fisbBody[0] = 1
        fisbBody[1] = 0x3A; fisbBody[2] = 0x0F; fisbBody[3] = 0x0B
        fisbBody[4] = 0x95; fisbBody[5] = 0xF7; fisbBody[6] = 0x10
        fisbBody[7] = 0xB2; fisbBody[8] = 0x80
        // Frame header: length=4 (0x02, 0x00), frame_type=0 (FIS-B APDU)
        fisbBody[9] = 0x02
        fisbBody[10] = 0x00
        // Product ID 413 = (6 << 6) | 29
        fisbBody[11] = UInt8((413 >> 6) & 0x1F)
        fisbBody[12] = UInt8(((413 & 0x3F) << 2) & 0xFC)
        fisbBody[13] = 0x48
        fisbBody[14] = 0x70
        logger.recordInbound(makeDataFrame(src: 0x10, svc: 0x30, body: fisbBody))

        await logger.drainRecording()
        let files = logger.listRawCaptureURLs()
        #expect(files.count == 1)
        #expect(logger.rawCaptureRecords == 7)

        let file = try #require(logger.rawCaptureFileURL)
        let tsv = try String(contentsOf: file, encoding: .utf8)
        let lines = tsv.split(separator: "\n", omittingEmptySubsequences: true)
        #expect(lines.first?.hasPrefix("0\tclock\t") == true)
        #expect(lines.count == 9)
        #expect(lines.contains { $0.contains("\tapp_state\t") })

        let rxRows = lines.dropFirst().filter { $0.contains("\tdevice_to_controller\t") }
        let txRows = lines.dropFirst().filter { $0.contains("\tcontroller_to_device\t") }
        #expect(rxRows.count == 5)
        #expect(txRows.count == 2)

        let secretOutHex = secretOut.map { String(format: "%02x", $0) }.joined()
        let secretInHex = secretIn.map { String(format: "%02x", $0) }.joined()
        #expect(!tsv.contains(secretOutHex))
        #expect(!tsv.contains(secretInHex))
        #expect(txRows.first?.hasSuffix(String(repeating: "00", count: secretOut.count)) == true)
        #expect(rxRows.first?.hasSuffix(String(repeating: "00", count: secretIn.count)) == true)

        let summaryLog = logger.exportText()
        #expect(summaryLog.contains("pids=[413]"))
    }

    @Test("Raw capture writes no files when logger or raw toggle is disabled")
    func rawCaptureWritesNothingWhenDisabled() {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let disabledLogger = ConnextDevWireLogger(
            isEnabled: false,
            logFileURL: tempDir.appendingPathComponent("a.log"),
            rawCaptureDirectoryURL: tempDir,
            rawCaptureEnabled: true
        )
        #expect(!disabledLogger.isRawCaptureEnabled)
        disabledLogger.recordInbound(Self.makeFpnRecord(src: 0x02, body: "FPN/RP:F:KEWR,N40415W074101"))
        disabledLogger.flushRawCapture()
        #expect(disabledLogger.rawCaptureFileURL == nil)
        #expect(!FileManager.default.fileExists(atPath: tempDir.path))

        let offToggleLogger = ConnextDevWireLogger(
            access: .fixture, isEnabled: true,
            logFileURL: tempDir.appendingPathComponent("b.log"),
            rawCaptureDirectoryURL: tempDir,
            rawCaptureEnabled: false
        )
        offToggleLogger.recordInbound(Self.makeFpnRecord(src: 0x02, body: "FPN/RP:F:KEWR,N40415W074101"))
        offToggleLogger.flushRawCapture()
        #expect(offToggleLogger.rawCaptureRecords == 0)
        #expect(offToggleLogger.listRawCaptureURLs().isEmpty)
    }

    @Test("Direct-To double-dot syntax imports target cleanly and selects existing coordinate waypoint without duplication")
    func handlesDirectToDoubleDotSyntax() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.clearFlightPlan()
        controller.sourceMode = .connextLiveTcp
        controller.isGarminAccessoryConnected = true
        let prevAutoSync = controller.autoSyncPanelRoute
        defer { controller.autoSyncPanelRoute = prevAutoSync }
        controller.autoSyncPanelRoute = true

        // 1. Standalone Direct-To from present position omits synthetic P.POS origin.
        let dtoOnly = Self.makeFpnRecord(src: 0x10, body: "FPN/RP:ON:N40347W074442..SBJ,N40350W074445")
        _ = controller.ingestConnextBytes(dtoOnly, nowMs: 6_000)
        controller.refreshPanelAndSurveillanceStatus()
        #expect(controller.flightPlanWaypoints.map(\.ident) == ["SBJ"])
        #expect(controller.panelSyncNote.contains("Direct-To SBJ"))

        // 2. Direct-To a user coordinate inside a loaded route activates the existing waypoint without duplicating.
        var routeAndDto = Self.makeFpnRecord(
            src: 0x02,
            body: "FPN/RP:F:N40,N40340W074588:F:SBJ,N40350W074445:F:N40404W073308"
        )
        routeAndDto.append(Self.makeFpnRecord(src: 0x10, body: "FPN/RP:ON:N40347W074442..N40404W073308"))
        _ = controller.ingestConnextBytes(routeAndDto, nowMs: 6_500)
        controller.refreshPanelAndSurveillanceStatus()
        #expect(controller.flightPlanWaypoints.count == 3)
        #expect(controller.activeWaypointIndex == 2)
        #expect(controller.panelSyncNote.contains("Direct-To"))
    }

    @Test("Auto-sync clears route when panel clears a previously synced route, but preserves pre-planned route on empty connect")
    func autoSyncHandlesPanelClearTransitionOnly() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.sourceMode = .connextLiveTcp
        controller.isGarminAccessoryConnected = true
        let prevAutoSync = controller.autoSyncPanelRoute
        defer { controller.autoSyncPanelRoute = prevAutoSync }
        controller.autoSyncPanelRoute = true

        // Initial connect to an empty panel must preserve the iPad's pre-planned route.
        let initial = controller.flightPlanWaypoints.map(\.ident)
        #expect(!initial.isEmpty)
        let emptyFpn = Self.makeFpnRecord(src: 0x02, body: "FPN/RP")
        _ = controller.ingestConnextBytes(emptyFpn, nowMs: 7_000)
        controller.refreshPanelAndSurveillanceStatus()
        #expect(controller.flightPlanWaypoints.map(\.ident) == initial)

        // Sync a real route, then clear it on the panel -> iPad clears as well.
        let route = Self.makeFpnRecord(src: 0x02, body: "FPN/RP:F:KEWR,N40415W074101:F:SBJ,N40350W074445")
        _ = controller.ingestConnextBytes(route, nowMs: 7_500)
        controller.refreshPanelAndSurveillanceStatus()
        #expect(controller.flightPlanWaypoints.map(\.ident) == ["KEWR", "SBJ"])

        let now = RecordingInstant.sessionNowMs
        for age in stride(from: UInt64(5_000), through: 0, by: -1_000) {
            controller.ingestDeviceGnss(
                latitudeDeg: 0, longitudeDeg: 0, gnssAltitudeM: 0,
                groundSpeedKt: 15, groundTrackTrueDeg: 0, nowMs: now - min(now, age)
            )
        }
        var clearBoth = Self.makeFpnRecord(src: 0x02, body: "FPN/RP")
        clearBoth.append(Self.makeFpnRecord(src: 0x10, body: "FPN/RP"))
        _ = controller.ingestConnextBytes(clearBoth, nowMs: RecordingInstant.sessionNowMs)
        controller.refreshPanelAndSurveillanceStatus()
        #expect(controller.flightPlanWaypoints.isEmpty)
        #expect(controller.panelSyncNote == "Panel cleared active flight plan.")
    }

    @Test("Loaded approach FPN/RP imports bare :AA: destination and captures :AP: tag")
    func importsLoadedApproachTag() {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.sourceMode = .connextLiveTcp
        controller.isGarminAccessoryConnected = true
        let prevAutoSync = controller.autoSyncPanelRoute
        defer { controller.autoSyncPanelRoute = prevAutoSync }
        controller.autoSyncPanelRoute = true

        var approach = Self.makeFpnRecord(
            src: 0x02,
            body: "FPN/RP:F:N40,N40340W074588:F:SBJ,N40350W074445:F:N40404W073308:AA:N51:AP:R04"
        )
        approach.append(Self.makeFpnRecord(src: 0x10, body: "FPN/RP"))
        _ = controller.ingestConnextBytes(approach, nowMs: 9_000)
        controller.refreshPanelAndSurveillanceStatus()
        #expect(controller.panelStatus.panelApproachTag == "R04")
        #expect(controller.flightPlanWaypoints.map(\.ident) == ["N40", "SBJ", "N4040W07331", "N51"])
    }

    @Test("Probe wire encoder matches Connext control format and blocks unsafe channels")
    func probeWireEncoderMatchesConnextControlFormatAndBlocksUnsafeChannels() {
        let baro1 = ConnextDevWireLogger.ChannelTuple(id: 0x2201, sub: 0x0000)
        let baro3 = ConnextDevWireLogger.ChannelTuple(id: 0x2203, sub: 0x0000)

        let poll = ConnextDevProbeWire.encodeControlPoll(baro1)
        #expect(poll == [0x01, 0x0D, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x22, 0x00, 0x00])

        let subAndPoll = ConnextDevProbeWire.encodeControlSubscribeAndPoll([baro1, baro3], param: 0x00)
        #expect(subAndPoll == [
            0x01, 0x20, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x01, 0x22, 0x00, 0x00, 0x01, 0x00, 0x01, 0x01, 0x22, 0x00, 0x00,
            0x00, 0x03, 0x22, 0x00, 0x00, 0x01, 0x00, 0x01, 0x03, 0x22, 0x00, 0x00,
        ])

        // Block auth/session control (svc=0x00, sub=0x0000) and FPL write slot (svc=0x50, src=0x01).
        #expect(ConnextDevProbeWire.encodeControlPoll(.init(id: 0x0000, sub: 0x0000)) == nil)
        #expect(ConnextDevProbeWire.encodeControlPoll(.init(id: 0x0002, sub: 0x0000)) == nil)
        #expect(ConnextDevProbeWire.encodeControlPoll(.init(id: 0x0004, sub: 0x0000)) == nil)
        #expect(ConnextDevProbeWire.encodeControlPoll(.init(id: 0x5001, sub: 0x1000)) == nil)
        #expect(ConnextDevProbeWire.encodeControlSubscribeAndPoll([
            .init(id: 0x0002, sub: 0x0000),
            .init(id: 0x5001, sub: 0x1000),
        ], param: 0x0A) == nil)

        // Allow subtype 0x2000 under svc=0x00.
        let sub2000 = ConnextDevProbeWire.encodeControlPoll(.init(id: 0x0000, sub: 0x2000))
        #expect(sub2000 == [0x01, 0x0D, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x20])

        // Default groups cover only staging probe channels with no duplicates or baseline overlap.
        let groups = ConnextDevProbeWire.probeGroups(advertisedCaps: [])
        let allTuples = groups.flatMap(\.tuples)
        let uniqueTuples = Set(allTuples)
        #expect(allTuples.count == 21)
        #expect(uniqueTuples.count == 21)
        #expect(uniqueTuples.isDisjoint(with: ConnextDevWireLogger.baselineChannels))

        // Extra advertised safe tuple appears in an extra-caps group; unsafe ones are ignored.
        let withExtra = ConnextDevProbeWire.probeGroups(advertisedCaps: [
            .init(id: 0x5001, sub: 0x1000),
            .init(id: 0x0002, sub: 0x0000),
            .init(id: 0x2299, sub: 0x0000),
        ])
        #expect(withExtra.last?.id == "extra-caps")
        #expect(withExtra.last?.tuples == [.init(id: 0x2299, sub: 0x0000)])
    }

    @Test("Wire logger writes TSV-safe markers, tracks discovered channels, and stays no-op when disabled")
    func devWireLoggerMarkersAndObservedChannelDiff() async throws {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let logURL = tempDir.appendingPathComponent("connext-dev.log")
        let logger = ConnextDevWireLogger(
            access: .fixture, isEnabled: true,
            logFileURL: logURL,
            rawCaptureDirectoryURL: tempDir,
            rawCaptureEnabled: true
        )

        logger.panelConnected()
        logger.recordMarker("BARO_UP", detail: "+0.30\tinHg")
        let snap = logger.captureProbeWindowSnapshot()

        // Feed a non-baseline 0x2201/0x0000 4-byte float record.
        var baroAlt: [UInt8] = [0x01, 0x0C, 0x00, 0x0C, 0x01, 0x22, 0x00, 0x00]
        withUnsafeBytes(of: Float(300.0).bitPattern.littleEndian) { baroAlt.append(contentsOf: $0) }
        logger.recordInbound(Data(baroAlt))
        await logger.drainRecording()

        let diff = logger.diffSince(snap)
        #expect(diff.newChannels.count == 1)
        #expect(diff.newChannels.first?.tuple == .init(id: 0x2201, sub: 0x0000))
        #expect(diff.newChannels.first?.isBaselineSubscribed == false)
        #expect(diff.newChannels.first?.rxCount == 1)
        #expect(diff.newChannels.first?.lastLen == 4)

        let logText = logger.exportText()
        #expect(logText.contains("MARK BARO_UP — +0.30 inHg"))

        let rawURL = try #require(logger.rawCaptureFileURL)
        let rawText = try String(contentsOf: rawURL, encoding: .utf8)
        let lines = rawText.split(separator: "\n", omittingEmptySubsequences: true)
        #expect(lines.contains(where: { $0.hasPrefix("# MARKER\t") && $0.contains("\tBARO_UP\t+0.30 inHg") }))
        // Every non-comment line must remain a strict 3-column TSV row.
        for line in lines where !line.hasPrefix("#") {
            #expect(line.split(separator: "\t").count == 3)
        }

        // Disabled logger performs zero writes and leaves empty state.
        let disabledDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: disabledDir) }
        let disabled = ConnextDevWireLogger(
            isEnabled: false,
            logFileURL: disabledDir.appendingPathComponent("disabled.log"),
            rawCaptureDirectoryURL: disabledDir,
            rawCaptureEnabled: true
        )
        disabled.recordMarker("SHOULD_NOT_WRITE", detail: "noop")
        disabled.recordInbound(Data(baroAlt))
        #expect(disabled.observedChannels.isEmpty)
        #expect(disabled.recentEntries.isEmpty)
        #expect(!FileManager.default.fileExists(atPath: disabledDir.path))
    }
}
