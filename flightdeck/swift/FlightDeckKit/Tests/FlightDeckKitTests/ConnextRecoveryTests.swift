import CryptoKit
import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Connext flight recovery")
struct ConnextRecoveryTests {
    private func verify(_ writer: ConnextFlightWriter) throws -> [String] {
        let folder = try #require(writer.folder)
        let data = try Data(contentsOf: folder.appendingPathComponent("manifest.json"))
        let manifest = try JSONDecoder().decode(ConnextFlightWriter.Manifest.self, from: data)
        return try manifest.parts.map { part in
            let bytes = try Data(contentsOf: folder.appendingPathComponent(part.name))
            #expect(part.sha256 == SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined())
            let text = String(decoding: bytes, as: UTF8.self)
            #expect(text.split(separator: "\n").count == part.rows)
            #expect(text.hasSuffix("\n"))
            return text
        }
    }

    @Test(arguments: ["backlog", "write_error", "low_disk"])
    func interruptedAndResumed(reason: String) throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let initial = ConnextRecordingState().json()
        let updated = ConnextRecordingState(flight_phase: "airborne").json()
        var failing = false
        let writer = ConnextFlightWriter(access: .fixture, root: root, available: {
            failing && reason == "low_disk" ? 1 : 900_000_000
        }, write: { file, bytes in
            if failing && reason == "write_error" {
                try file.write(contentsOf: bytes.prefix(4))
                throw CocoaError(.fileWriteUnknown)
            }
            try file.write(contentsOf: bytes)
        })
        writer.connect(at: .init(ms: 100))
        writer.record("app_state", initial, at: .init(ms: 110))
        writer.record("device_pressure", "1000.000", at: .init(ms: 120))
        writer.flush(at: .init(ms: 120))
        let before = try verify(writer)
        failing = true
        if reason == "backlog" {
            writer.backlog(at: .init(ms: 200), count: 2, state: updated)
        } else {
            writer.record("device_pressure", "999.000", at: .init(ms: 200))
            writer.flush(at: .init(ms: 200))
            writer.record("app_state", updated, at: .init(ms: 210))
            writer.tick(at: .init(ms: 60200))
        }
        #expect(try verify(writer) == before)
        #expect(writer.warning?.contains("paused") == true)
        failing = false
        let resumed: UInt64 = reason == "backlog" ? 1200 : 120200
        if reason != "backlog" {
            writer.tick(at: .init(ms: resumed - 1))
            #expect(try verify(writer) == before)
        }
        writer.tick(at: .init(ms: resumed))
        writer.record("device_pressure", "998.000", at: .init(ms: resumed + 10))
        writer.flush(at: .init(ms: resumed + 10))
        let after = try verify(writer)
        #expect(after.count == (reason == "backlog" ? 1 : 2))
        let lines = after.joined().split(separator: "\n").map(String.init)
        let gaps = lines.filter { $0.contains("\tgap\t") }
        #expect(gaps.count == 1)
        let gap = try #require(gaps.first)
        #expect(gap == "\(resumed - 100)\tgap\t{\"reason\":\"\(reason)\",\"from_ms\":100,\"dropped\":2}")
        let following = lines.drop(while: { $0 != gap }).dropFirst()
        #expect(following.first == "\(resumed - 100)\tapp_state\t\(updated)")
        #expect(following.last?.hasSuffix("\tdevice_pressure\t998.000") == true)
        let message = try #require(writer.warning)
        #expect(message.contains("resumed"))
        #expect(message.contains("\((resumed - 200) / 1000) s"))
        writer.backlog(at: .init(ms: resumed + 20), count: 1, state: updated)
        #expect(writer.warning?.contains(reason.replacingOccurrences(of: "_", with: " ")) == true)
    }

    @Test func markerAgeUsesSessionMilliseconds() {
        #expect(RecordingInstant(ms: 300_000, sessionMs: 7100).delay(since: 6100) == 1000)
        #expect(RecordingInstant(ms: 300_000, sessionMs: 7100).delay(since: 7200) == 0)
    }

    @Test func locationReplayKeepsItsOriginalSessionTime() {
        let fix = Date(timeIntervalSince1970: 1000)
        var clock = DeviceFixClock()
        let first = clock.timestamp(for: fix, utc: fix.addingTimeInterval(1), sessionMs: 5000)
        let replay = clock.timestamp(for: fix, utc: fix.addingTimeInterval(-5), sessionMs: 15000)
        #expect(first == 4000)
        #expect(replay == first)
    }

    @Test func invalidLocationSpeedIsMissing() {
        #expect(DeviceSensorBridge.speedKnots(-1) == nil)
        #expect(DeviceSensorBridge.speedKnots(.nan) == nil)
        #expect(DeviceSensorBridge.speedKnots(0) == 0)
    }

    @Test(arguments: ["backlog", "low_disk", "write_error"])
    func expiredFlightDoesNotInventRecovery(reason: String) throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        var failing = false
        let writer = ConnextFlightWriter(access: .fixture, root: root, partLimit: 1024, available: {
            failing && reason == "low_disk" ? 1 : 900_000_000
        }, write: { file, bytes in
            if failing && reason == "write_error" { throw CocoaError(.fileWriteUnknown) }
            try file.write(contentsOf: bytes)
        })
        writer.connect(at: .init(ms: 100))
        for t in 101...103 {
            writer.record("device_to_controller", String(repeating: "01", count: 360), at: .init(ms: UInt64(t)))
        }
        writer.flush(at: .init(ms: 104))
        let before = try verify(writer)
        #expect(before.count == 3)
        failing = true
        if reason == "backlog" {
            writer.backlog(at: .init(ms: 200), count: 20, state: nil)
        } else {
            writer.record("device_pressure", "900.000", at: .init(ms: 200))
        }
        writer.disconnect(at: .init(ms: 201))
        if reason != "backlog" {
            writer.tick(at: .init(ms: 60201))
            writer.tick(at: .init(ms: 120201))
        }
        failing = false
        writer.tick(at: .init(ms: 1800201))
        #expect(try verify(writer) == before)
        #expect(writer.warning?.contains("resumed") == false)
    }

    @MainActor @Test func saturatedQueueAcceptsTheNextRow() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let queue = ConnextRecordingQueue(access: .fixture, root: root, capacity: 1) { _ in }
        queue.connect(at: RecordingInstant())
        let release = DispatchSemaphore(value: 0)
        let admitted = queue.submit { _ in _ = release.wait(timeout: .now() + 5) }
        #expect(admitted)
        for _ in 0..<4 {
            let accepted = queue.submit { _ in }
            #expect(!accepted)
            if !accepted { queue.drop(at: RecordingInstant()) { ConnextRecordingState().json() } }
        }
        release.signal()
        _ = await queue.drain()
        let resumed = queue.submit { writer in
            writer.record("device_pressure", "1000.000", at: RecordingInstant())
        }
        #expect(resumed)
        let snapshot = await queue.drain()
        let file = try #require(snapshot.file)
        let text = try String(contentsOf: file, encoding: .utf8)
        #expect(text.contains("\"dropped\":4}"))
        #expect(text.hasSuffix("\tdevice_pressure\t1000.000\n"))
    }
}
