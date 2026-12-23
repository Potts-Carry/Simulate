import CryptoKit
import Foundation
import Observation
import Testing
@testable import FlightDeckKit

@Suite("Chart-set cache and observation isolation")
@MainActor
struct ChartSetCacheAndObservationTests {
    private static let now = Date(timeIntervalSince1970: 1_796_000_000) // inside the 2026-10-29 cycle

    private static func scratchDefaults() throws -> UserDefaults {
        let suite = "chart-set-cache-test-\(UUID().uuidString)"
        return try #require(UserDefaults(suiteName: suite))
    }

    private static func sheetEntry(
        _ id: String,
        from: String,
        until: String,
        sha: String,
        cid: String
    ) -> String {
        """
        {"authority": "faa_vfr_sectional_chartpack", "airac": "x", "effective_on": "\(from.prefix(10))",
         "next_effective_on": "\(until.prefix(10))", "effective_from_utc": "\(from)",
         "effective_until_utc": "\(until)", "file": "sectional-\(id).chartpack",
         "url": "file:///missing-\(id)", "ipfs_cid": "\(cid)", "sha256_hex": "\(sha)", "size_bytes": 4104}
        """
    }

    @Test("Chart set snapshot cache eliminates repeated disk scans and invalidates on disk mutations")
    func snapshotCacheAndInvalidation() async throws {
        let base = FileManager.default.temporaryDirectory.appendingPathComponent("cache-guard-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: base) }
        let storeDir = base.appendingPathComponent("store", isDirectory: true)
        let sectionalRoot = base.appendingPathComponent("chartpack", isDirectory: true)
        let gateway = base.appendingPathComponent("ipfs", isDirectory: true)
        try FileManager.default.createDirectory(at: gateway, withIntermediateDirectories: true)

        let body = Data("MLCHART1".utf8) + Data((0..<2048).map { UInt8($0 % 251) })
        try body.write(to: gateway.appendingPathComponent("bafycache"))
        let sha = SHA256.hash(data: body).map { String(format: "%02x", $0) }.joined()
        let json = "{\"entries\": [" + Self.sheetEntry(
            "seattle", from: "2026-10-29T09:01:00Z", until: "2026-12-24T09:01:00Z", sha: sha, cid: "bafycache"
        ) + "]}"
        let sheet = try #require(SectionalChartpack.sheets(
            in: AeroDataPackStore.parseRemoteManifestEntries(Data(json.utf8)), at: Self.now
        ).first)

        let store = AeroDataPackStore(storeDirectory: storeDir, subscriptionDefaults: try Self.scratchDefaults())
        store.removeOrOffloadPack(for: .faaVfrSectional)

        // 50 repeated reads when empty must trigger only a single disk scan.
        let missesBeforeEmpty = store.chartSetCacheMissCount
        for _ in 0..<50 {
            #expect(store.usVfrChartStatus(at: Self.now, sectionalRoot: sectionalRoot) == .notDownloaded)
            _ = store.chartSetInstallSummary(for: .sectional, at: Self.now, root: sectionalRoot)
        }
        #expect(store.chartSetCacheMissCount - missesBeforeEmpty == 1)

        // Direct ChartSheets.install (bypassing AeroDataPackStore) must invalidate via diskMutationRevision.
        let gatewayBase = gateway.absoluteString.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        _ = try await ChartSheets.install(sheet, gatewayBaseUrls: [gatewayBase], root: sectionalRoot)

        let beforeEffective = Date(timeIntervalSince1970: 1_793_000_000) // before 2026-10-29
        let afterExpiry = Date(timeIntervalSince1970: 1_799_000_000) // after 2026-12-24
        let missesAfterInstall = store.chartSetCacheMissCount
        for _ in 0..<100 {
            #expect(store.usVfrChartStatus(at: Self.now, sectionalRoot: sectionalRoot).isValidForUse)
            #expect(store.usVfrChartStatus(at: beforeEffective, sectionalRoot: sectionalRoot) == .notYetEffective)
            #expect(store.usVfrChartStatus(at: afterExpiry, sectionalRoot: sectionalRoot).isExpiredInvalid)
            let summary = store.chartSetInstallSummary(for: .sectional, at: Self.now, root: sectionalRoot)
            #expect(summary.validCount == 1)
        }
        #expect(store.chartSetCacheMissCount - missesAfterInstall == 1)

        // A change in another folder says nothing about this one.
        let missesBeforeOtherFolder = store.chartSetCacheMissCount
        try ChartSheets.removeAllEditions(
            of: "seattle", root: base.appendingPathComponent("other", isDirectory: true)
        )
        #expect(store.usVfrChartStatus(at: Self.now, sectionalRoot: sectionalRoot).isValidForUse)
        #expect(store.chartSetCacheMissCount == missesBeforeOtherFolder)

        // Direct ChartSheets.remove must also invalidate immediately on the next read.
        try ChartSheets.remove(sheet, root: sectionalRoot)
        let missesBeforeRemoveRead = store.chartSetCacheMissCount
        #expect(store.usVfrChartStatus(at: Self.now, sectionalRoot: sectionalRoot) == .notDownloaded)
        #expect(store.chartSetCacheMissCount - missesBeforeRemoveRead == 1)
    }

    @Test("FlightDeckController.isOwnshipAirborne deduplicates high-frequency stepPadFrame ticks")
    func isOwnshipAirborneDeduplicatesSteadyTicks() throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("airborne-obs-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }

        let store = AeroDataPackStore(storeDirectory: dir, subscriptionDefaults: try Self.scratchDefaults())
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        controller.sourceMode = .connextLiveTcp
        controller.allowDeviceGnssFallback = true
        controller.deviceSensors.stop()

        // Seed initial taxi state (< 40 kt).
        var ts: UInt64 = 1_000
        controller.ingestDeviceGnss(
            latitudeDeg: 40.775,
            longitudeDeg: -73.999,
            gnssAltitudeM: 12.0,
            pressureAltitudeFt: 50.0,
            groundSpeedKt: 5.0,
            groundTrackTrueDeg: 90.0,
            nowMs: ts
        )
        _ = controller.stepPadFrame(nowMs: ts + 10, forcePublishUi: true)
        #expect(!controller.isOwnshipAirborne)

        final class FlagBox: @unchecked Sendable {
            var count = 0
        }

        // 30 taxi frames below threshold -> zero observation notifications.
        let taxiBox = FlagBox()
        withObservationTracking {
            _ = controller.isOwnshipAirborne
        } onChange: {
            taxiBox.count &+= 1
        }
        for step in 1...30 {
            ts += 100
            controller.ingestDeviceGnss(
                latitudeDeg: 40.775,
                longitudeDeg: -73.999,
                gnssAltitudeM: 12.0,
                pressureAltitudeFt: 50.0,
                groundSpeedKt: Double(2 + (step % 14)),
                groundTrackTrueDeg: 90.0,
                nowMs: ts
            )
            _ = controller.stepPadFrame(nowMs: ts + 10, forcePublishUi: true)
        }
        #expect(taxiBox.count == 0)
        #expect(!controller.isOwnshipAirborne)

        // Crossing > 40 kt triggers exactly 1 state transition.
        ts += 100
        controller.ingestDeviceGnss(
            latitudeDeg: 40.775,
            longitudeDeg: -73.999,
            gnssAltitudeM: 350.0,
            pressureAltitudeFt: 1150.0,
            groundSpeedKt: 65.0,
            groundTrackTrueDeg: 90.0,
            nowMs: ts
        )
        _ = controller.stepPadFrame(nowMs: ts + 10, forcePublishUi: true)
        #expect(taxiBox.count == 1)
        #expect(controller.isOwnshipAirborne)

        // 30 steady cruise frames above threshold -> zero observation notifications.
        let cruiseBox = FlagBox()
        withObservationTracking {
            _ = controller.isOwnshipAirborne
        } onChange: {
            cruiseBox.count &+= 1
        }
        for step in 1...30 {
            ts += 100
            controller.ingestDeviceGnss(
                latitudeDeg: 40.775,
                longitudeDeg: -73.999,
                gnssAltitudeM: 500.0,
                pressureAltitudeFt: 1650.0,
                groundSpeedKt: Double(95 + (step % 25)),
                groundTrackTrueDeg: 90.0,
                nowMs: ts
            )
            _ = controller.stepPadFrame(nowMs: ts + 10, forcePublishUi: true)
        }
        #expect(cruiseBox.count == 0)
        #expect(controller.isOwnshipAirborne)

        // Dropping back below 40 kt triggers 1 landing transition.
        ts += 100
        controller.ingestDeviceGnss(
            latitudeDeg: 40.775,
            longitudeDeg: -73.999,
            gnssAltitudeM: 12.0,
            pressureAltitudeFt: 50.0,
            groundSpeedKt: 15.0,
            groundTrackTrueDeg: 90.0,
            nowMs: ts
        )
        _ = controller.stepPadFrame(nowMs: ts + 10, forcePublishUi: true)
        #expect(cruiseBox.count == 1)
        #expect(!controller.isOwnshipAirborne)
    }
}
