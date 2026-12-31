import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Staging session boundaries")
struct ConnextSessionTests {
    @Test func productionRefusesForcedLoggingStepsAndPackets() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        #expect(FlightDeckBuildGate.resolveEnvironment() == .production)
        let logger = ConnextDevWireLogger(
            isEnabled: true, logFileURL: root.appendingPathComponent("test.log"),
            rawCaptureDirectoryURL: root, rawCaptureEnabled: true
        )
        logger.isRawCaptureEnabled = true
        logger.panelConnected()
        logger.recordInbound(Data([1, 9, 0, 12, 1, 34, 0, 0, 1]))
        logger.recordMarker("STEP_START", detail: "hold-course")
        logger.refreshReport(all: true)
        await logger.drainRecording()
        #expect(!logger.isEnabled)
        #expect(logger.rawCaptureFileURL == nil)
        #expect(logger.flightReport == nil)
        #expect(!FileManager.default.fileExists(atPath: root.path))
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        let runner = controller.connextGroundProbe
        #expect(runner.steps.isEmpty)
        runner.runAutoCapsSweep(controller: controller)
        #expect(!runner.isRunningAutoSweep)
        let packet = try #require(ConnextDevProbeWire.encodeControlPoll(.init(id: 0x2201)))
        #expect(!controller.sendDevProbePackets([packet]))
        #expect(controller.connextDevLogger.rawCaptureRecords == 0)
    }

    @Test func noDispatchWithoutCurrentGroundPermission() throws {
        let packet = try #require(ConnextDevProbeWire.encodeControlPoll(.init(id: 0x2201)))
        for (phase, fresh, allowed) in [("airborne", true, false), ("unknown", true, false),
            ("on_ground", false, false), ("on_ground", true, true)] {
            var delivered = 0
            let result = ConnextDevProbeWire.dispatch([packet], permitted: {
                ConnextDevProbeWire.ready(environment: .staging, phase: phase, speedFresh: fresh, interlock: true)
            }) { _ in delivered += 1 }
            #expect(result == allowed)
            #expect(delivered == (allowed ? 1 : 0))
        }
        #expect(!ConnextDevProbeWire.ready(environment: .production, phase: "on_ground", speedFresh: true, interlock: true))
        var live = true
        var sent = 0
        let completed = ConnextDevProbeWire.dispatch([packet, packet], permitted: { live }) { _ in
            sent += 1
            live = false
        }
        #expect(!completed)
        #expect(sent == 1)
    }

    @Test func sessionUsesCatalogueAndRecordedState() throws {
        let json = """
        {"settled":0,"entries":[{"test":{"id":"hold-course","question":"Course?","how":"Enter the inbound course."},
        "group":"ramp","progress":"Waiting for a reply","step":{"id":"hold-course","active":true,"needs_retry":false,"value":"","input":"Course"},
        "summary":"Not seen","verdict":{"state":"not_seen"}}],"flights":[]}
        """
        let report = try #require(ConnextFlightReport.decode(Data(json.utf8)))
        let row = try #require(report.entries.first)
        #expect(row.test.how == "Enter the inbound course.")
        #expect(row.group == .ramp)
        #expect(row.step?.active == true)
        #expect(row.step?.needsRetry == false)
        #expect(row.progress == "Waiting for a reply")
        #expect(row.verdict?.state == .unseen)
    }
}

extension ConnextSessionTests {
    @Test func productionWriterCannotCreateFolder() {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let writer = ConnextFlightWriter(root: root)
        writer.connect(at: RecordingInstant())
        writer.record("device_pressure", "1013.25", at: RecordingInstant())
        writer.flush()
        #expect(writer.file == nil)
        #expect(!FileManager.default.fileExists(atPath: root.path))
    }
}
