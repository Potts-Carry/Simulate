import CryptoKit
import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Connext flight recording")
struct ConnextRecordingTests {
    private func root() -> URL {
        FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    }

    @Test func threeHoursRotateWithoutRetainingRows() throws {
        let dir = root()
        defer { try? FileManager.default.removeItem(at: dir) }
        let writer = ConnextFlightWriter(access: .fixture, root: dir)
        writer.connect(at: .init(ms: 0))
        let payload = String(repeating: "00", count: 2048)
        for second in 0..<10800 {
            writer.record("device_to_controller", payload, at: .init(ms: UInt64(second * 1000)))
            if second.isMultiple(of: 60) { #expect(writer.bufferedBytes <= 65536) }
        }
        writer.flush()
        let folder = try #require(writer.folder)
        let data = try Data(contentsOf: folder.appendingPathComponent("manifest.json"))
        let manifest = try JSONDecoder().decode(ConnextFlightWriter.Manifest.self, from: data)
        #expect(manifest.version == 2)
        #expect(manifest.parts.count == 3)
        var count = 0
        for part in manifest.parts {
            let bytes = try Data(contentsOf: folder.appendingPathComponent(part.name))
            #expect(bytes.count <= 16 * 1024 * 1024)
            #expect(part.sha256 == SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined())
            let lines = String(decoding: bytes, as: UTF8.self).split(separator: "\n")
            #expect(lines.first?.contains("\tclock\t") == true)
            #expect(part.rows == lines.count)
            for line in lines where line.contains("\tdevice_to_controller\t") {
                #expect(line.hasPrefix("\(count * 1000)\t"))
                count += 1
            }
        }
        #expect(count == 10800)
    }

    @Test func reconnectClockJumpAndExpiry() throws {
        let dir = root()
        defer { try? FileManager.default.removeItem(at: dir) }
        let writer = ConnextFlightWriter(access: .fixture, root: dir)
        writer.connect(at: .init(ms: 123))
        let folder = try #require(writer.folder)
        writer.disconnect(at: .init(ms: 124))
        writer.connect(at: .init(ms: 10000))
        #expect(writer.folder == folder)
        writer.record("device_pressure", "1000.123", at: .init(ms: 60123, utc: .distantPast))
        writer.disconnect(at: .init(ms: 61000))
        let part = folder.appendingPathComponent("part-001.tsv")
        let text = try String(contentsOf: part, encoding: .utf8)
        #expect(text.contains("60000\tclock\t"))
        #expect(text.contains("60000\tdevice_pressure\t1000.123"))
        writer.record("device_pressure", "900.000", at: .init(ms: 1861000))
        writer.flush()
        #expect(try String(contentsOf: part, encoding: .utf8) == text)
        writer.connect(at: .init(ms: 1862000))
        #expect(writer.folder != folder)
    }

    @Test func limitsPreserveActiveFlightAndRecover() throws {
        let dir = root()
        defer { try? FileManager.default.removeItem(at: dir) }
        let writer = ConnextFlightWriter(access: .fixture, root: dir, partLimit: 1024, totalLimit: 24576)
        writer.connect(at: .init(ms: 0))
        let first = try #require(writer.folder)
        writer.disconnect(at: .init(ms: 1))
        writer.connect(at: .init(ms: 1800001))
        let active = try #require(writer.folder)
        for n in 0..<100 {
            writer.record("device_to_controller", String(repeating: "a", count: 800), at: .init(ms: 1800002 + UInt64(n)))
        }
        #expect(writer.warning != nil)
        #expect(!FileManager.default.fileExists(atPath: first.path))
        #expect(FileManager.default.fileExists(atPath: active.path))
        writer.disconnect(at: .init(ms: 1900000))
        writer.connect(at: .init(ms: 3800000))
        #expect(writer.warning == nil)
        let low = ConnextFlightWriter(access: .fixture, root: dir, available: { 1 })
        low.connect(at: .init(ms: 0))
        #expect(low.warning != nil)
    }

    @MainActor @Test func pairedDevicesNeverReachLogs() async throws {
        let dir = root()
        defer { try? FileManager.default.removeItem(at: dir) }
        let logger = ConnextDevWireLogger(access: .fixture, isEnabled: true, logFileURL: dir.appendingPathComponent("test.log"), rawCaptureEnabled: true)
        logger.panelConnected()
        logger.recordInbound(Data([1, 12, 0, 12, 8, 16, 0, 0, 65, 66, 67, 68]))
        logger.recordPressure(1013.25)
        await logger.drainRecording()
        let part = try #require(logger.rawCaptureFileURL)
        let text = try String(contentsOf: part, encoding: .utf8)
        #expect(!text.contains("41424344"))
        #expect(text.contains("010a000c081000000400"))
        #expect(text.contains("device_pressure\t1013.250"))
        #expect(!logger.exportText().contains("ABCD"))
        #expect(!logger.exportText().contains("41424344"))
    }

    @MainActor @Test func unsafeTuplesAndRawBypassAreBlocked() throws {
        for id in [UInt16(0x1008), 0x2101, 0x2001, 0x2003, 0x2005] + Array(UInt16(0x1010)...0x1019) {
            let key = ConnextDevWireLogger.ChannelTuple(id: id)
            #expect(!ConnextDevProbeWire.isAllowedReadOnlyProbe(key))
            #expect(!ConnextDevProbeWire.probeGroups(advertisedCaps: [key]).flatMap(\.tuples).contains(key))
        }
        let poll = try #require(ConnextDevProbeWire.encodeControlPoll(.init(id: 0x2201)))
        #expect(ConnextDevProbeWire.canSend(poll, allowed: true))
        #expect(!ConnextDevProbeWire.canSend(poll, allowed: false))
        #expect(!ConnextDevProbeWire.canSend(poll + poll, allowed: true))
        #expect(ConnextDevGroundProbeRunner().steps.isEmpty)
    }

    @MainActor @Test func guidedChecksWriteExactlyOnePairAndValue() async throws {
        let dir = root()
        defer { try? FileManager.default.removeItem(at: dir) }
        let logger = ConnextDevWireLogger(access: .fixture, isEnabled: true, logFileURL: dir.appendingPathComponent("test.log"), rawCaptureEnabled: true)
        logger.panelConnected()
        await logger.drainRecording()
        let runner = ConnextDevGroundProbeRunner(logger: logger)
        let ids = ["obs-vor", "obs-fix", "hold-left", "hold-nm", "hold-altitude", "constraint", "send-wait", "restart", "hold-course"]
        // Simulate each completed checkpoint without requiring the staging Rust library.
        func checkpoint(_ id: String, active: Bool) throws {
            let json = """
            {"settled":0,"entries":[{"test":{"id":"\(id)","question":"Check?"},
            "summary":"Not seen","step":{"id":"\(id)","input":"Value","value":"","active":\(active)}}],"flights":[]}
            """
            logger.flightReport = try #require(ConnextFlightReport.decode(Data(json.utf8)))
            logger.stepPending = false
        }
        for id in ids {
            try checkpoint(id, active: false)
            runner.begin(id: id, logger: logger)
            runner.begin(id: id, logger: logger)
            try checkpoint(id, active: true)
            runner.complete(id: id, value: "  ", logger: logger)
            runner.complete(id: id, value: "090", logger: logger)
            runner.complete(id: id, value: "180", logger: logger)
            try checkpoint(id, active: false)
            #expect(runner.steps.first?.active == false)
        }
        await logger.drainRecording()
        let part = try #require(logger.rawCaptureFileURL)
        let text = try String(contentsOf: part, encoding: .utf8)
        let markers = text.split(separator: "\n").filter { $0.hasPrefix("# MARKER\t") }
        #expect(markers.count == 2 * ids.count)
        for id in ids {
            #expect(markers.filter { $0.hasSuffix("\tSTEP_START\t\(id)") }.count == 1)
            #expect(markers.filter { $0.hasSuffix("\tSTEP_END\t\(id) value=090") }.count == 1)
        }
    }

    @Test func sweepsLeaveNoSubscriptions() throws {
        let groups = ConnextDevProbeWire.probeGroups(advertisedCaps: [.init(id: 0x2299)])
        for group in groups {
            let packets = ConnextDevProbeWire.encodePackets(for: group)
            #expect(packets.count == group.tuples.count)
            for packet in packets {
                #expect(ConnextDevProbeWire.canSend(packet, allowed: true))
                #expect(!ConnextDevProbeWire.canSend(packet, allowed: false))
            }
            let subscribe = try #require(ConnextDevProbeWire.encodeControlSubscribeAndPoll(group.tuples, param: 0))
            #expect(!ConnextDevProbeWire.canSend(subscribe, allowed: true))
        }
    }

    @MainActor @Test func stateChangesAndGpsRemainSeparateFromManifest() async throws {
        let dir = root()
        defer { try? FileManager.default.removeItem(at: dir) }
        let logger = ConnextDevWireLogger(access: .fixture, isEnabled: true, logFileURL: dir.appendingPathComponent("test.log"), rawCaptureEnabled: true)
        logger.panelConnected()
        logger.state.flight_phase = "airborne"
        logger.recordState()
        logger.recordState()
        logger.recordGPS([0, 0, nil, nil, 50, 90, 20])
        logger.enqueue { $0.software(["2.91", "2.91", "TEST0001", "ABCDEF", "6.73"]) }
        logger.panelDisconnected()
        await logger.drainRecording()
        let part = try #require(logger.rawCaptureFileURL)
        let text = try String(contentsOf: part, encoding: .utf8)
        #expect(text.split(separator: "\n").filter { $0.contains("\tapp_state\t") }.count == 2)
        #expect(text.contains("\tdevice_gps\t0.0,0.0,,,50.0,90.0,20.0\n"))
        let data = try Data(contentsOf: part.deletingLastPathComponent().appendingPathComponent("manifest.json"))
        let manifest = try JSONDecoder().decode(ConnextFlightWriter.Manifest.self, from: data)
        #expect(manifest.panelSoftware == ["2.91", "6.73"])
    }
}
