import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Postflight panel report")
struct ConnextReportTests {
    @Test func decodesReportAndSharesWholeAssessment() throws {
        let json = #"{"settled":1,"entries":[{"test":{"id":"gps-5hz","question":"Are fixes steady?"},"summary":"Settled"}],"flights":[{"cut":false}]}"#
        let report = try #require(ConnextFlightReport.decode(Data(json.utf8)))
        let entry = try #require(report.entries.first)
        #expect(entry.test.id == "gps-5hz")
        #expect(report.title == "Flight report · 1 of 1 settled")
        #expect(report.share == json)
        #expect(ConnextFlightReport.decode(Data()) == nil)
    }

    @Test func manifestMarksOpenGapUntilRecovery() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let writer = ConnextFlightWriter(access: .fixture, root: dir)
        writer.connect(at: .init(ms: 100))
        let folder = try #require(writer.folder)
        let url = folder.appendingPathComponent("manifest.json")
        func saved() throws -> ConnextFlightWriter.Manifest {
            try JSONDecoder().decode(ConnextFlightWriter.Manifest.self, from: Data(contentsOf: url))
        }
        writer.backlog(at: .init(ms: 200), count: 3, state: nil)
        let gap = try #require(try saved().openGap)
        #expect(gap.from_ms == 100)
        #expect(gap.dropped == 3)
        writer.tick(at: .init(ms: 300))
        #expect(try saved().openGap == nil)
    }
}

extension ConnextReportTests {
    @MainActor @Test func constraintRequiresBothReadings() {
        #expect(ConnextDevGroundProbeRunner.constraintValue(before: " 2000 ", after: "none") == "2000->none")
        #expect(ConnextDevGroundProbeRunner.constraintValue(before: "", after: "2000") == nil)
        #expect(ConnextDevGroundProbeRunner.constraintValue(before: "2000", after: " ") == nil)
    }

    @MainActor @Test func currentAndSavedFlightsAreDistinctAndGroundOnly() {
        let current = URL(fileURLWithPath: "/current")
        let saved = URL(fileURLWithPath: "/saved")
        let folders = ConnextFlightReport.folders(current: current, saved: [saved, current], all: true)
        #expect(folders == [current, saved])
        #expect(ConnextFlightReport.folders(current: current, saved: [saved], all: false) == [current])
        #expect(ConnextFlightReport.folders(current: nil, saved: [saved], all: true) == [saved])
        let logger = ConnextDevWireLogger(isEnabled: false)
        logger.reportPhase("on_ground")
        #expect(logger.reportOnGround)
        logger.reportPhase("airborne")
        #expect(!logger.reportOnGround)
        #expect(logger.flightReport == nil)
        logger.reportPhase("unknown")
        #expect(logger.reportOnGround)
    }

    @Test func showsConflictsFirstAndKeepsMeasurement() throws {
        let json = """
        {"settled":1,"entries":[
        {"test":{"id":"a","question":"Rate?"},"summary":"Settled: body rate, 32.0 counts per °/s","verdict":{"state":"settled"}},
        {"test":{"id":"b","question":"Route?"},"summary":"Contradicted: route changed","verdict":{"state":"contradicted"}}
        ],"flights":[{"cut":false}]}
        """
        let report = try #require(ConnextFlightReport.decode(Data(json.utf8)))
        #expect(report.entries.first?.id == "b")
        #expect(report.entries.last?.summary == "Settled: body rate, 32.0 counts per °/s")
    }
}

extension ConnextReportTests {
    @MainActor @Test func offlineReportsAndImmediateTakeoffCancellation() {
        let logger = ConnextDevWireLogger(access: .fixture, isEnabled: true, rawCaptureEnabled: false)
        #expect(logger.reportOnGround)
        logger.panelConnected()
        #expect(!logger.reportOnGround)
        logger.reportPhase("on_ground")
        #expect(logger.reportOnGround)
        logger.reportPhase("unknown")
        #expect(!logger.reportOnGround)
        logger.panelDisconnected()
        #expect(logger.reportOnGround)
        logger.reportBusy = true
        logger.reportEvent("takeoff")
        #expect(!logger.reportBusy)
        #expect(!logger.reportOnGround)
        logger.panelDisconnected()
        #expect(!logger.reportOnGround)
        logger.reportPhase("unknown")
        #expect(logger.reportOnGround)
    }

    @Test func partialConflictsFollowContradictionsAndExclusionsAreListed() throws {
        let json = """
        {"settled":0,"entries":[
        {"test":{"id":"a","question":"First?"},"summary":"Pending","verdict":{"state":"not_enough_data"}},
        {"test":{"id":"b","question":"Second?"},"summary":"Early","conflicts":1,"verdict":{"state":"not_enough_data"}},
        {"test":{"id":"c","question":"Third?"},"summary":"Mismatch","verdict":{"state":"contradicted"}}
        ],"flights":[{"cut":true,"excluded":true,"issues":["Missing manifest"]}]}
        """
        let report = try #require(ConnextFlightReport.decode(Data(json.utf8)))
        #expect(report.entries.map(\.id) == ["c", "b", "a"])
        #expect(report.exclusions == ["Flight 1 excluded · Missing manifest"])
    }
}
