import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Unified NotamCoordinator Graphic TFR & redb Cold-Start")
struct GraphicTfrTests {
    private let index = """
        [{"notam_id":"6/3491","facility":"ZMA","type":"SPACE OPERATIONS","mod_abs_time":"202612160158"}]
        """
    private let start = Date(timeIntervalSince1970: 1_797_670_140)

    private func cape() throws -> String {
        let source = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        let path = source.appendingPathComponent("../../../../crates/flightdeck-map/src/airspace/tfr/tests/cape.xml")
        return try String(contentsOf: path, encoding: .utf8)
    }

    @Test("Controller + redb CacheStore persist scheduled TFR across cold restart and advance offline")
    func scheduledAndColdRestart() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let xml = try cape()
        let before = start.addingTimeInterval(-1)

        do {
            let store = AeroDataPackStore(storeDirectory: dir)
            store.setReferenceUtcOverride(before)
            store.removeOrOffloadPack(for: .faaNasrAirspace)
            let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
            controller.ingestGraphicTfrIndex(index, nowUtcS: Int64(before.timeIntervalSince1970))
            controller.ingestGraphicTfrDetails(["6/3491": xml], nowUtcS: Int64(before.timeIntervalSince1970))

            #expect(controller.cachedNoticeOverlay?.mappedIds == ["6/3491"])
            #expect(controller.nextGraphicTfrChangeUtc == nil) // overridden reference clock
            let hits = controller.airspacesAtPoint(latitudeDeg: 28.6, longitudeDeg: -80.58)
            let hit = try #require(hits.first)
            #expect(hit.localType == "SCHEDULED")
            #expect(hit.altitudeSummary == "Surface to FL180")
            #expect(hit.upperDatum == "fl" && hit.upperFt == 18_000)
        }

        // Cold restart in a fresh controller instance pointing at the same redb cache directory.
        let store2 = AeroDataPackStore(storeDirectory: dir)
        store2.setReferenceUtcOverride(start)
        store2.removeOrOffloadPack(for: .faaNasrAirspace)
        let controller2 = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store2)
        #expect(controller2.graphicTfrGeoJson.contains("ACTIVE"))
        let hitsActive = controller2.airspacesAtPoint(latitudeDeg: 28.6, longitudeDeg: -80.58)
        #expect(hitsActive.first?.localType == "ACTIVE")

        // Offline expiration without network.
        store2.setReferenceUtcOverride(start.addingTimeInterval(3 * 3600 + 27 * 60))
        controller2.refreshCachedNoticeProjections()
        #expect(controller2.airspacesAtPoint(latitudeDeg: 28.6, longitudeDeg: -80.58).isEmpty)
    }

    @Test("The iPad style bridge exposes both interior profiles and separate TFR states")
    func profiles() {
        let layers = FlightDeckAeroStyleLayers.graphicTfrs()
        let ids = layers.compactMap { $0["id"] as? String }
        #expect(ids.contains("graphic-tfr-lower-scheduled"))
        #expect(ids.contains("graphic-tfr-unverified"))
        for stack in [layers, FlightDeckAeroStyleLayers.inspectedAirspace(), FlightDeckAeroStyleLayers.briefingVolumes()] {
            let modes = stack.compactMap { ($0["paint"] as? [String: Any])?["fill-extrusion-translucent-profile"] as? String }
            #expect(modes.contains("fade-top"))
        }
    }

    @Test("A failed detail stays pending and produces no assumed boundary")
    func partial() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = AeroDataPackStore(storeDirectory: dir)
        store.setReferenceUtcOverride(start)
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        controller.ingestGraphicTfrIndex(index, nowUtcS: Int64(start.timeIntervalSince1970))
        let overlay = try #require(controller.cachedNoticeOverlay)
        #expect(overlay.listed == 1 && overlay.pending == 1)
        #expect(overlay.mappedIds.isEmpty)
    }

    @Test("FAA visibility, briefing dedup, STALE fail-safe, and NMS tombstone badge follow Rust NotamCoordinator")
    func mapAndBriefing() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = AeroDataPackStore(storeDirectory: dir)
        store.setReferenceUtcOverride(start)
        store.removeOrOffloadPack(for: .faaNasrAirspace)
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        let xml = try cape()
        let nowS = Int64(start.timeIntervalSince1970)
        controller.ingestGraphicTfrIndex(index, nowUtcS: nowS)
        controller.ingestGraphicTfrDetails(["6/3491": xml], nowUtcS: nowS)

        let briefing = BriefingAttentionItem(
            id: "tfr-0-6/3491",
            category: .tfr,
            severity: .warning,
            code: "ZMA",
            title: "Cape Canaveral",
            summary: "Space operations",
            encodedText: "!FDC 6/3491 ZMA",
            passing: BriefingPassing(
                earliest: start.addingTimeInterval(600),
                latest: start.addingTimeInterval(1200),
                summary: "Route crosses TFR"
            ),
            effective: BriefingEffectiveTime(
                start: start,
                end: start.addingTimeInterval(7200)
            )
        )
        let bundle = LeidosBriefingBundle(
            id: UUID(),
            fetchedAt: start,
            kind: .route(
                departure: "KDAB",
                destination: "KPBI",
                routeString: "KDAB KPBI",
                corridorWidthNm: 25
            ),
            aircraftTailNumber: "N172SP",
            aircraftType: "C172",
            flightRules: .vfr,
            departureInstantUtc: "2026-12-19T08:49:00Z",
            briefingIdentifier: "BRF-1",
            pdfData: nil,
            simpleText: nil,
            attentionItems: [briefing],
            digest: BriefingDigest(
                headline: "1 TFR",
                spokenSummary: "1 TFR",
                tfrCount: 1,
                closedUnsafeNotamCount: 0,
                weatherHazardCount: 0,
                notamCount: 0,
                stationCategories: [:],
                topAttentionSummaries: [],
                aiPromptContext: ""
            ),
            upstreamLatencyMs: 0
        )
        controller.archiveBriefingIntoNotices(bundle, nowUtcS: nowS)

        // Verify effective end window transitions cleanly to .expired once elapsed.
        let expiredBadges = controller.briefingStatusBadges(for: bundle.id.uuidString.lowercased())
        #expect(expiredBadges["tfr-0-6/3491"]?.status == .active)
        store.setReferenceUtcOverride(start.addingTimeInterval(8000))
        let afterEndBadges = controller.briefingStatusBadges(for: bundle.id.uuidString.lowercased())
        #expect(afterEndBadges["tfr-0-6/3491"]?.status == .expired)
        store.setReferenceUtcOverride(start)

        func hits() -> [InspectedAirspace] {
            controller.airspacesAtPoint(latitudeDeg: 28.6, longitudeDeg: -80.58)
        }
        #expect(controller.graphicTfrGeoJson.contains("ACTIVE"))
        #expect(hits().map(\.ident) == ["FDC 6/3491"])
        #expect(controller.briefingMapItems([briefing], selected: []).isEmpty)
        #expect(controller.briefingMapItems([briefing], selected: ["tfr-0-6/3491"]) == [briefing])

        controller.setTfrOverlayVisible(false)
        #expect(hits().isEmpty)
        #expect(controller.graphicTfrGeoJson == BriefingGeoJsonBuilder.emptyFeatureCollection)
        controller.setTfrOverlayVisible(true)

        // Simulate NMS retiring FDC 6/3491 via tombstone.
        let tombPayload = Data("""
        {
          "as_of_utc": "2026-12-19T08:51:00Z",
          "cursor_utc": "2026-12-19T08:51:00Z",
          "delta": true,
          "stale": false,
          "cache_age_s": 0,
          "source": "faa_nms",
          "sources": ["faa_nms"],
          "coverage": "complete",
          "upstream_status": "ok",
          "items": [],
          "tombstones": [{
            "notam": {
              "nms_id": "NMS_ID_63491",
              "notam_id": "FDC 6/3491",
              "canonical_key": "fdc:6/3491",
              "accountability": "ZMA",
              "location": "ZMA",
              "classification": "FDC",
              "keyword": "TFR",
              "severity": "warning",
              "effective_start_utc": "2026-12-19T08:49:00Z",
              "cancelled": true,
              "last_updated_utc": "2026-12-19T08:51:00Z"
            },
            "cancelled_at_utc": "2026-12-19T08:51:00Z",
            "replaced_by": "FDC 6/3499"
          }]
        }
        """.utf8)
        controller.ingestNmsEnvelopeJson(jsonData: tombPayload, nowUtcS: nowS + 120)
        #expect(hits().isEmpty)
        let badges = controller.briefingStatusBadges(for: bundle.id.uuidString.lowercased())
        #expect(badges["tfr-0-6/3491"]?.status == .cancelledByNms)
    }
}
