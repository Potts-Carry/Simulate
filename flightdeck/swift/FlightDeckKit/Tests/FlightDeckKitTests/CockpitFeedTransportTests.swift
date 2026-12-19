import Foundation
import QuartzCore
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("CockpitFeed UDP loopback & auth")
struct CockpitFeedTransportTests {
    private static func makeController(root: URL, suite: String) throws -> FlightDeckController {
        let defaults = try #require(UserDefaults(suiteName: "\(suite)-\(UUID().uuidString)"))
        let packStore = AeroDataPackStore(
            storeDirectory: root.appendingPathComponent("packs"),
            subscriptionDefaults: defaults
        )
        let brf = BriefingSettingsStore(
            defaults: defaults,
            settingsKey: "brf",
            useKeychain: false,
            environment: .staging
        )
        return FlightDeckController(
            body: .earthWgs84Egm96,
            dataPackStore: packStore,
            fleetStore: AircraftFleetStore(defaults: defaults, storageKey: "fleet"),
            briefingSettingsStore: brf,
            fplStoreBaseDir: root.appendingPathComponent("fpl").path
        )
    }

    @Test("Emitter streams encrypted state & traffic over localhost UDP and rejects wrong key")
    func loopbackUdpStreamsStateAndTrafficAndRejectsBadKey() async throws {
        let fm = FileManager.default
        let rootA = fm.temporaryDirectory.appendingPathComponent("fd-cf-a-\(UUID().uuidString)", isDirectory: true)
        let rootB = fm.temporaryDirectory.appendingPathComponent("fd-cf-b-\(UUID().uuidString)", isDirectory: true)
        defer {
            try? fm.removeItem(at: rootA)
            try? fm.removeItem(at: rootB)
        }

        let tx = try Self.makeController(root: rootA, suite: "cf-a")
        let rx = try Self.makeController(root: rootB, suite: "cf-b")
        defer {
            tx.stopCockpitFeed()
            rx.stopCockpitFeed()
        }

        let key = Data(repeating: 0x42, count: 32)
        #expect(tx.setCockpitFeedExplicitKey(key))
        #expect(rx.setCockpitFeedExplicitKey(key))

        rx.startCockpitFeedReceiver(port: 0, advertiseBonjour: false)
        var boundPort: UInt16?
        for _ in 0..<40 {
            if let p = rx.cockpitFeedListener?.boundPort, p > 0 {
                boundPort = p
                break
            }
            try await Task.sleep(for: .milliseconds(25))
        }
        let port = try #require(boundPort)

        tx.startCockpitFeedEmitter(browseBonjour: false)
        tx.cockpitFeedEmitter?.addDirectPeer(host: "127.0.0.1", port: port)
        try await Task.sleep(for: .milliseconds(60))

        // Feed X-Plane/ForeFlight UDP attitude + GNSS + traffic into emitter (event-driven TX path).
        let nowMs = UInt64(max(CACurrentMediaTime() * 1000.0, 1_000))
        _ = tx.ingestXPlaneUdpBytes(Data("XGPSMSFS,-74.1745,40.6895,1200.0,90.0,62.0".utf8), nowMs: nowMs)
        _ = tx.ingestXPlaneUdpBytes(Data("XATTMSFS,92.0,3.5,14.0".utf8), nowMs: nowMs)
        _ = tx.ingestXPlaneUdpBytes(Data("XTRAMSFS,1122334,40.70,-74.16,2500,0,1,270.0,120.0,N918SK".utf8), nowMs: nowMs)
        tx.sessionHandle.emitCockpitFeedStateIfActive(nowMonoUs: cockpitFeedNowMonoUs())
        tx.sessionHandle.emitCockpitFeedTrafficIfActive(nowMonoUs: cockpitFeedNowMonoUs())

        for _ in 0..<40 {
            rx.refreshCockpitFeedStatus()
            if rx.cockpitFeedSummary.rxPackets >= 2 {
                break
            }
            try await Task.sleep(for: .milliseconds(30))
        }
        rx.refreshCockpitFeedStatus()
        #expect(rx.cockpitFeedSummary.rxPackets >= 1)
        #expect(rx.cockpitFeedSummary.activeSenderId != 0)
        #expect(!rx.cockpitFeedSummary.activeSourceLabel.isEmpty)
        #expect(rx.cockpitFeedSummary.estimatedLatencyMs >= 0.0)
        let frame = try #require(rx.stepFrame(nowMs: nowMs + 10))
        #expect(frame.ownship.gnssValid)

        // Wrong key packet must be rejected and increment authRejected without breaking active sender.
        let badEmitter = CockpitFeedUdpEmitter()
        badEmitter.addDirectPeer(host: "127.0.0.1", port: port)
        try await Task.sleep(for: .milliseconds(40))
        let badKey = Data(repeating: 0xEE, count: 32)
        #expect(tx.setCockpitFeedExplicitKey(badKey))
        tx.sessionHandle.emitCockpitFeedStateIfActive(nowMonoUs: cockpitFeedNowMonoUs())
        badEmitter.stop()
        try await Task.sleep(for: .milliseconds(80))
        rx.refreshCockpitFeedStatus()
        #expect(rx.cockpitFeedSummary.authRejected >= 1)
    }
}
