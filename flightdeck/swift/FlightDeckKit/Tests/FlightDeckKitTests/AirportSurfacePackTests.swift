import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Airport Surface & Unified NASR Data Pack Tests")
struct AirportSurfacePackTests {
    private static func makeTempDir(_ prefix: String) -> URL {
        FileManager.default.temporaryDirectory
            .appendingPathComponent("\(prefix)-\(UUID().uuidString)", isDirectory: true)
    }

    @Test("Manifest slug mapping recognizes direct and folded FAA NASR airport_surface entries")
    func manifestSlugMapping() {
        #expect(AeroDataAuthority.fromManifestSlug("faa_airport_surface") == .faaAirportSurface)
        #expect(AeroDataAuthority.fromManifestSlug("faa-airport-surface") == .faaAirportSurface)
        #expect(
            AeroDataAuthority.fromManifestSlug("faa_nasr", fileName: "airport_surface.pmtiles")
                == .faaAirportSurface
        )
        #expect(
            AeroDataAuthority.fromManifestSlug(
                "faa_nasr",
                fileName: "https://github.com/SokolySystems/Flightbag/releases/download/airac-2026-11-26/airport_surface.pmtiles"
            ) == .faaAirportSurface
        )
        #expect(AeroDataAuthority.fromManifestSlug("faa_nasr", fileName: "airspace.pmtiles") == .faaNasrAirspace)
        #expect(AeroDataAuthority.fromManifestSlug("faa_nasr", fileName: "nasr_waypoints.bin") == .faaNasrWaypoints)
        #expect(AeroDataAuthority.faaAirportSurface.expectedFileName == "airport_surface.pmtiles")
        #expect(AeroDataAuthority.faaAirportSurface.isPmtilesArchive)
        #expect(!AeroDataAuthority.faaAirportSurface.isChartSeries)
    }

    @Test("Bundled airport_surface_faa_airport_surface manifest seeds resolvedPackSet and enforces expiry")
    func bundledSurfaceSeedAndExpiry() throws {
        let base = Self.makeTempDir("surface-seed-test")
        let resDir = base.appendingPathComponent("resources", isDirectory: true)
        let storeDir = base.appendingPathComponent("store", isDirectory: true)
        try FileManager.default.createDirectory(at: resDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: base) }

        let pmUrl = resDir.appendingPathComponent("airport_surface.pmtiles")
        try Data("PMTilesStub".utf8).write(to: pmUrl)
        let sha = try AeroDataPackStore.computeFileSha256Hex(at: pmUrl)

        let manifestJson = """
        {
          "schema_version": 1,
          "edition_id": "flightbag-us-airport-surface-2026-11-26",
          "authority": "faa_airport_surface",
          "airac_code": "2612",
          "effective_date": "2026-11-26",
          "expires_date": "2026-12-24",
          "effective_from_utc": "2026-11-26T09:01:00Z",
          "effective_until_utc": "2026-12-24T09:01:00Z",
          "airport_surface_pmtiles": {
            "file": "airport_surface.pmtiles",
            "size_bytes": 11,
            "sha256_hex": "\(sha)",
            "min_zoom": 11,
            "max_zoom": 15,
            "bounds": [-179.9, 17.5, -64.0, 71.6]
          }
        }
        """
        try Data(manifestJson.utf8).write(
            to: resDir.appendingPathComponent("airport_surface_faa_airport_surface.json")
        )

        let defaultsSuite = "AirportSurfacePackTests-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: defaultsSuite))
        defer { defaults.removePersistentDomain(forName: defaultsSuite) }

        let store = AeroDataPackStore(
            storeDirectory: storeDir,
            resourceDirectoryOverride: resDir,
            subscriptionDefaults: defaults
        )

        let midUtc = try #require(AiracCycleGrid.parseIso8601Utc("2026-12-10T12:00:00Z"))
        store.setReferenceUtcOverride(midUtc)
        #expect(store.validity(for: .faaAirportSurface).isValidForUse)
        let resolved = store.resolvedPackSet()
        #expect(resolved.airportSurface?.filePath == pmUrl.path)
        #expect(resolved.airportSurface?.minZoom == 11)
        #expect(resolved.airportSurface?.maxZoom == 15)

        let expiredUtc = try #require(AiracCycleGrid.parseIso8601Utc("2026-12-25T12:00:00Z"))
        store.setReferenceUtcOverride(expiredUtc)
        #expect(store.validity(for: .faaAirportSurface).isExpiredInvalid)
        #expect(store.resolvedPackSet().airportSurface == nil)

        store.setReferenceUtcOverride(midUtc)
        store.removeProductBundle(AeroDataPackStore.nasrBundleAuthorities)
        #expect(!store.isProductBundleSubscribed(AeroDataPackStore.nasrBundleAuthorities))
        #expect(store.validity(for: .faaAirportSurface) == .notDownloaded)
    }

    @Test("NASR subscription migration v3->v4 subscribes faaAirportSurface when NASR is subscribed")
    func subscriptionMigrationAddsAirportSurface() throws {
        let base = Self.makeTempDir("surface-mig-test")
        defer { try? FileManager.default.removeItem(at: base) }

        let defaultsSuite = "AirportSurfaceMigTests-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: defaultsSuite))
        defer { defaults.removePersistentDomain(forName: defaultsSuite) }

        var pre = AeroSubscriptions(defaults: defaults)
        pre.seedVersion = 3
        pre.set(.product(.faaNasrAirspace), subscribed: true)
        pre.set(.product(.faaNasrWaypoints), subscribed: true)

        let store = AeroDataPackStore(
            storeDirectory: base.appendingPathComponent("store", isDirectory: true),
            subscriptionDefaults: defaults
        )
        #expect(store.subscriptions.seedVersion >= 4)
        #expect(store.isProductBundleSubscribed(AeroDataPackStore.nasrBundleAuthorities))

        store.activity.phases[.product(.faaNasrAirspace)] = .verifying
        store.activity.phases[.product(.faaNasrWaypoints)] = .downloading(0.5)
        store.activity.phases[.product(.faaAirportSurface)] = .queued
        let phase = store.bundleDownloadPhase(for: AeroDataPackStore.nasrBundleAuthorities)
        #expect(phase == .downloading(0.5))
    }
}
