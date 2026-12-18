import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("FAA graphic TFR overlay")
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

    @Test("The native client and Rust bridge render a scheduled TFR without any briefing")
    func scheduled() async throws {
        let cache = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: cache) }
        let xml = try cape()
        let client = GraphicTfrClient(fetch: { [index] path in
            switch path {
            case "/tfrapi/getTfrList": return index
            case "/download/detail_6_3491.xml": return xml
            default: throw URLError(.badURL)
            }
        }, cacheURL: cache)
        let before = start.addingTimeInterval(-1)
        let frame = try await client.refresh(cache: "", now: before, reference: before)
        #expect(frame.requests.isEmpty)
        #expect(frame.overlay.mappedIds == ["6/3491"])
        #expect(frame.overlay.nextChange == 1_797_670_140)
        let hits = frame.hits(at: 1_797_670_139, stale: false, latitude: 28.6, longitude: -80.58)
        let hit = try #require(hits.first)
        #expect(hit.localType == "SCHEDULED")
        #expect(hit.altitudeSummary == "SFC - FL180")
        #expect(hit.upperDatum == "fl" && hit.upperFt == 18_000)
        let loaded = await client.cached(now: start, reference: start, stale: true)
        #expect(loaded?.overlay.geojson.contains("STALE") == true)
        let expired = await client.cached(now: start.addingTimeInterval(90_000), reference: start, stale: true)
        #expect(expired == nil)
        let refreshed = await client.snapshot(cache: frame.catalog, reference: start, stale: false, index: index)
        #expect(refreshed?.requests.isEmpty == true)
        #expect(refreshed?.overlay.geojson.contains("ACTIVE") == true)
        #expect(refreshed?.overlay.nextChange == 1_797_682_560)
    }

    @Test("The iPad style bridge exposes both interior profiles and separate TFR states")
    func profiles() {
        let layers = FlightDeckAeroStyleLayers.graphicTfrs()
        let ids = layers.compactMap { $0["id"] as? String }
        #expect(ids.contains("graphic-tfr-lower-scheduled"))
        #expect(ids.contains("graphic-tfr-unverified"))
        for stack in [layers, FlightDeckAeroStyleLayers.inspectedAirspace(), FlightDeckAeroStyleLayers.briefingVolumes()] {
            let modes = stack.compactMap { ($0["paint"] as? [String: Any])?["fill-extrusion-translucent-profile"] as? String }
            #expect(modes.contains("density"))
            #expect(modes.contains("open-density"))
        }
    }

    @Test("A failed detail stays pending and produces no assumed boundary")
    func partial() async throws {
        let client = GraphicTfrClient(fetch: { [index] path in
            guard path == "/tfrapi/getTfrList" else { throw URLError(.timedOut) }
            return index
        }, cacheURL: nil)
        let frame = try await client.refresh(cache: "", now: start, reference: start)
        #expect(frame.overlay.listed == 1 && frame.overlay.pending == 1)
        #expect(frame.overlay.mappedIds.isEmpty)
        #expect(frame.requests.first?.id == "6/3491")
    }

    @Test("FAA visibility, map holds and briefing duplicates follow the same plotted restriction")
    func mapAndBriefing() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: dir) }
        let store = AeroDataPackStore(storeDirectory: dir)
        store.setReferenceUtcOverride(start)
        store.removeOrOffloadPack(for: .faaNasrAirspace)
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        let xml = try cape()
        let client = GraphicTfrClient(fetch: { [index] path in
            path.hasSuffix(".xml") ? xml : index
        }, cacheURL: nil)
        let frame = try await client.refresh(cache: "", now: start, reference: start)
        controller.publishGraphicTfrs(frame, stale: false)
        let briefing = BriefingAttentionItem(
            id: "cape", category: .tfr, severity: .warning, code: "ZMA",
            title: "Cape Canaveral", summary: "Space operations", encodedText: "!FDC 6/3491 ZMA"
        )
        func hits() -> [InspectedAirspace] {
            controller.airspacesAtPoint(latitudeDeg: 28.6, longitudeDeg: -80.58)
        }
        #expect(controller.graphicTfrGeoJson.contains("ACTIVE"))
        #expect(hits().map(\.ident) == ["FDC 6/3491"])
        #expect(controller.briefingMapItems([briefing], selected: []).isEmpty)
        #expect(controller.briefingMapItems([briefing], selected: ["cape"]) == [briefing])
        controller.setTfrOverlayVisible(false)
        #expect(hits().isEmpty)
        #expect(controller.graphicTfrGeoJson == BriefingGeoJsonBuilder.emptyFeatureCollection)
        controller.setTfrOverlayVisible(true)
        let stale = await client.snapshot(cache: frame.catalog, reference: start, stale: true)
        controller.publishGraphicTfrs(stale, stale: true)
        #expect(hits().first?.localType == "STALE")
        #expect(controller.briefingMapItems([briefing], selected: []) == [briefing])
        store.setReferenceUtcOverride(start.addingTimeInterval(3 * 3600 + 27 * 60))
        #expect(hits().isEmpty)
    }
}
