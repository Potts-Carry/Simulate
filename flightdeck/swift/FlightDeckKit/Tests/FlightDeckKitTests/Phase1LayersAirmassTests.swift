import Foundation
import Testing
@testable import FlightDeckKit

@MainActor
@Suite("Phase 1 Layers, Airmass, Surveillance & Flight FFI")
struct Phase1LayersAirmassTests {
    private func makeIsolatedController() -> (FlightDeckController, URL) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let store = AeroDataPackStore(storeDirectory: dir)
        store.removeOrOffloadPack(for: .faaNasrAirspace)
        return (FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store), dir)
    }

    @Test("LayerConfiguration JSON sync roundtrips through Rust FlightDeckSession")
    func layerConfigSyncRoundtrip() throws {
        let controller = FlightDeckController(body: .earthWgs84Egm96)
        let payload: [String: Any] = [
            "traffic_enabled": true,
            "traffic_filter_mode": 1,
            "internet_traffic_enabled": true,
            "airspace_altitude_cap_enabled": true,
            "airspace_altitude_cap_above_ft": 3_500,
            "airport_surface_enabled": false,
            "flight_plan_route_enabled": true,
            "notices_tfr_visible": true,
            "plate_overlay_enabled": true,
            "weather_radar_enabled": true,
        ]
        let inputData = try JSONSerialization.data(withJSONObject: payload)
        controller.syncLayerConfigurationJson(inputData)

        let roundtrippedData = try #require(controller.fetchLayerConfigurationJson())
        let roundtripped = try #require(
            try JSONSerialization.jsonObject(with: roundtrippedData) as? [String: Any]
        )
        #expect((roundtripped["traffic_enabled"] as? Bool) == true)
        #expect((roundtripped["traffic_filter_mode"] as? Int) == 1)
        #expect((roundtripped["internet_traffic_enabled"] as? Bool) == true)
        #expect((roundtripped["airspace_altitude_cap_enabled"] as? Bool) == true)
        #expect((roundtripped["airspace_altitude_cap_above_ft"] as? Int) == 3_500)
        #expect((roundtripped["airport_surface_enabled"] as? Bool) == false)
        #expect((roundtripped["flight_plan_route_enabled"] as? Bool) == true)
        #expect((roundtripped["notices_tfr_visible"] as? Bool) == true)
        #expect((roundtripped["plate_overlay_enabled"] as? Bool) == true)
        #expect((roundtripped["weather_radar_enabled"] as? Bool) == true)
    }

    @Test("AWC METAR JSON ingests into Rust Airmass and exports station GeoJSON")
    func awcMetarIngestAndGeoJson() throws {
        let (controller, tempDir) = makeIsolatedController()
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let obsTime = Int64(Date().timeIntervalSince1970) - 300
        let sample: [[String: Any]] = [[
            "icaoId": "KEWR",
            "obsTime": obsTime,
            "lat": 40.6925,
            "lon": -74.1687,
            "temp": 14.0,
            "dewp": 6.0,
            "wdir": 270,
            "wspd": 12,
            "visib": "10+",
            "fltCat": "VFR",
            "rawOb": "KEWR 141251Z 27012KT 10SM FEW040 14/06 A3012",
        ]]
        let data = try JSONSerialization.data(withJSONObject: sample)
        let ingested = controller.ingestAwcWeatherJson(kind: "metar", data: data)
        #expect(ingested > 0)
        #expect(controller.airmassSummary.stationReportCount >= 1)
        #expect(controller.airmassSummary.productCount >= 1)
        #expect(controller.airmassSummary.primarySource == "AWC")

        let geojsonStr = controller.airmassGeoJson()
        let geojsonData = try #require(geojsonStr.data(using: .utf8))
        let fc = try #require(try JSONSerialization.jsonObject(with: geojsonData) as? [String: Any])
        #expect((fc["type"] as? String) == "FeatureCollection")
        let features = try #require(fc["features"] as? [[String: Any]])
        #expect(!features.isEmpty)
    }

    @Test("FlightRecord upserts and binds 1:1 with Briefing in Rust FlightStore")
    func flightRecordAndBriefingBinding() {
        let defaults = UserDefaults.standard
        let previous = defaults.data(forKey: FlightDeckController.flightStoreDefaultsKey)
        defer {
            if let previous {
                defaults.set(previous, forKey: FlightDeckController.flightStoreDefaultsKey)
            } else {
                defaults.removeObject(forKey: FlightDeckController.flightStoreDefaultsKey)
            }
        }
        defaults.removeObject(forKey: FlightDeckController.flightStoreDefaultsKey)

        let (controller, tempDir) = makeIsolatedController()
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let record = FlightRecordModel(
            id: "flight-test-1",
            departure: "KEWR",
            destination: "KMMU",
            routeString: "KEWR SBJ KMMU",
            cruiseAltitudeFt: 4_500,
            aircraftId: "N172SP",
            status: "planned",
            updatedUtcS: Int64(Date().timeIntervalSince1970)
        )
        controller.upsertFlightRecord(record)
        #expect(controller.activeFlightRecord?.id == "flight-test-1")

        controller.bindBriefingToActiveFlight(briefingId: "briefing-abc-123")
        #expect(controller.activeFlightRecord?.id == "flight-test-1")
        #expect(controller.activeFlightRecord?.briefingId == "briefing-abc-123")
        #expect(defaults.data(forKey: FlightDeckController.flightStoreDefaultsKey) != nil)
    }

    @Test("Viewport sync, zoom-scaled Internet ADS-B radius, and custom relay URL override")
    func viewportAndInternetAdsbRelay() {
        let defaults = UserDefaults.standard
        let previousRelay = defaults.string(forKey: FlightDeckController.internetAdsbRelayUrlDefaultsKey)
        defer {
            if let previousRelay {
                defaults.set(previousRelay, forKey: FlightDeckController.internetAdsbRelayUrlDefaultsKey)
            } else {
                defaults.removeObject(forKey: FlightDeckController.internetAdsbRelayUrlDefaultsKey)
            }
        }

        let controller = FlightDeckController(body: .earthWgs84Egm96)
        controller.updateMapViewport(latDeg: 40.6925, lonDeg: -74.1687, spanNm: 45.0, zoom: 9.5)
        #expect(abs(controller.mapReferenceLatitudeDeg - 40.6925) < 1e-6)
        #expect(abs(controller.mapReferenceLongitudeDeg - (-74.1687)) < 1e-6)

        controller.setInternetAdsbRelayURL("https://adsb-relay.example.com/v2")
        #expect(controller.internetAdsbRelayURL == "https://adsb-relay.example.com/v2")
        #expect(defaults.string(forKey: FlightDeckController.internetAdsbRelayUrlDefaultsKey) == "https://adsb-relay.example.com/v2")

        #expect(InternetAdsbPoller.radiusNm(forZoom: 12.0) <= InternetAdsbPoller.radiusNm(forZoom: 5.0))
        let customUrl = NetworkFeedEndpoint(relayBaseURL: "https://adsb-relay.example.com/").url(
            latitudeDeg: 40.6925,
            longitudeDeg: -74.1687,
            radiusNm: 60
        )
        #expect(customUrl?.absoluteString == "https://adsb-relay.example.com/v2/lat/40.6925/lon/-74.1687/dist/60")
    }

    @Test("METAR flight category fails closed on missing ceiling/visibility and handles composite SM across FFI, AWC JSON, and map GeoJSON")
    func metarFailClosedAndMapStationsRegression() throws {
        // 1) 4 mandatory parser & FFI cases
        #expect(FlightDeckController.metarFlightCategory(from: "KJFK 141851Z 27010KT 10SM VV/// 12/10 A2992") == "UNKNOWN")
        #expect(FlightDeckController.metarFlightCategory(from: "KLGA 141851Z 27010KT CLR 12/10 A2992") == "UNKNOWN")
        #expect(FlightDeckController.metarFlightCategory(from: "KEWR 141851Z 27010KT 1 1/2SM BR BKN010 12/10 A2992") == "IFR")
        #expect(FlightDeckController.metarFlightCategory(from: "KTEB 141851Z 27010KT 10SM SKC 12/10 A2992") == "VFR")

        // 2) TouchPlanning AirportWeatherSnapshot must NOT default missing fltCat to "VFR"
        let touchJson = try JSONSerialization.data(withJSONObject: [[
            "icaoId": "KJFK",
            "rawOb": "KJFK 141851Z 27010KT 10SM VV/// 12/10 A2992",
        ]])
        let vvSnap = try #require(AirportWeatherSnapshot.parseAwcMetarJson(touchJson, fallbackStation: "KJFK"))
        #expect(vvSnap.flightCategory == "UNKNOWN")

        let ifrTouchJson = try JSONSerialization.data(withJSONObject: [[
            "icaoId": "KEWR",
            "rawOb": "KEWR 141851Z 27010KT 1 1/2SM BR BKN010 12/10 A2992",
        ]])
        let ifrSnap = try #require(AirportWeatherSnapshot.parseAwcMetarJson(ifrTouchJson, fallbackStation: "KEWR"))
        #expect(ifrSnap.flightCategory == "IFR")

        // 3) Full Airmass ingest -> map stations GeoJSON fail-closed regression
        let (controller, tempDir) = makeIsolatedController()
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let nowUtcS = Int64(Date().timeIntervalSince1970)
        let sample: [[String: Any]] = [
            [
                "icaoId": "KJFK",
                "lat": 40.6398,
                "lon": -73.7789,
                "obsTime": nowUtcS - 300,
                "rawOb": "KJFK 141851Z 27010KT 10SM VV/// 12/10 A2992",
            ],
            [
                "icaoId": "KLGA",
                "lat": 40.7769,
                "lon": -73.8740,
                "obsTime": nowUtcS - 300,
                "rawOb": "KLGA 141851Z 27010KT CLR 12/10 A2992",
            ],
            [
                "icaoId": "KEWR",
                "lat": 40.6895,
                "lon": -74.1745,
                "obsTime": nowUtcS - 300,
                "rawOb": "KEWR 141851Z 27010KT 1 1/2SM BR BKN010 12/10 A2992",
            ],
            [
                "icaoId": "KTEB",
                "lat": 40.8501,
                "lon": -74.0608,
                "obsTime": nowUtcS - 300,
                "rawOb": "KTEB 141851Z 27010KT 10SM SKC 12/10 A2992",
            ],
        ]
        let awcData = try JSONSerialization.data(withJSONObject: sample)
        let ingested = controller.ingestAwcWeatherJson(kind: "metar", data: awcData)
        #expect(ingested == 4)

        let geoStr = controller.airmassStationsGeoJson(nowUtcS: nowUtcS)
        let geoData = try #require(geoStr.data(using: .utf8))
        let fc = try #require(try JSONSerialization.jsonObject(with: geoData) as? [String: Any])
        let features = try #require(fc["features"] as? [[String: Any]])
        func props(for station: String) -> [String: Any]? {
            features.first { (($0["properties"] as? [String: Any])?["station"] as? String) == station }?["properties"] as? [String: Any]
        }

        let kjfk = try #require(props(for: "KJFK"))
        #expect((kjfk["flight_cat"] as? String) == "UNKNOWN")
        #expect((kjfk["label"] as? String) == "KJFK UNK")
        #expect((kjfk["stale"] as? Bool) == false)

        let klga = try #require(props(for: "KLGA"))
        #expect((klga["flight_cat"] as? String) == "UNKNOWN")
        #expect((klga["label"] as? String) == "KLGA UNK")

        let kewr = try #require(props(for: "KEWR"))
        #expect((kewr["flight_cat"] as? String) == "IFR")
        #expect((kewr["label"] as? String) == "KEWR IFR")

        let kteb = try #require(props(for: "KTEB"))
        #expect((kteb["flight_cat"] as? String) == "VFR")
        #expect((kteb["label"] as? String) == "KTEB VFR")
    }

    @Test("Leidos briefing weather seeds Airmass and fails closed on missing observation timestamp")
    func leidosBriefingWeatherAndUnknownAgeFailClosed() throws {
        let (controller, tempDir) = makeIsolatedController()
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let prevRev = controller.airmassOverlayRevision
        let nowUtcS = Int64(Date().timeIntervalSince1970)
        let metarItem = BriefingAttentionItem(
            id: "metar-kn51",
            category: .metar,
            severity: .advisory,
            code: "KN51",
            title: "KN51 METAR",
            summary: "KN51 10SM VV///",
            encodedText: "KN51 10SM VV///",
            flightCategory: nil,
            latitudeDeg: 40.6,
            longitudeDeg: -74.9,
            geometry: .point(latitudeDeg: 40.6, longitudeDeg: -74.9),
            effective: nil
        )
        let advItem = BriefingAttentionItem(
            id: "sigmet-w1",
            category: .weatherAdvisory,
            severity: .warning,
            code: "SIGMET WHISKEY 1",
            title: "SIGMET WHISKEY 1 ICE",
            summary: "Moderate icing",
            geometry: .polygon(ringLonLat: [
                [-75.0, 40.0], [-73.5, 40.0], [-73.5, 41.2], [-75.0, 41.2], [-75.0, 40.0],
            ]),
            sections: ["ws"],
            altitude: BriefingAltitudeRange(lowerFt: 3_000, upperFt: 12_000, datum: .msl),
            effective: BriefingEffectiveTime(
                start: Date(timeIntervalSince1970: TimeInterval(nowUtcS - 600)),
                end: Date(timeIntervalSince1970: TimeInterval(nowUtcS + 7_200))
            )
        )
        let bundle = LeidosBriefingBundle(
            fetchedAt: Date(timeIntervalSince1970: TimeInterval(nowUtcS)),
            kind: .route(departure: "KEWR", destination: "KMMU", routeString: "DCT", corridorWidthNm: 25),
            aircraftTailNumber: "N172SP",
            aircraftType: "C172",
            flightRules: .vfr,
            departureInstantUtc: "2026-12-14T18:00:00Z",
            briefingIdentifier: "NG-123",
            pdfData: nil,
            attentionItems: [metarItem, advItem],
            digest: BriefingDigest(
                headline: "KEWR-KMMU",
                spokenSummary: "Test briefing",
                tfrCount: 0,
                closedUnsafeNotamCount: 0,
                weatherHazardCount: 1,
                notamCount: 0,
                stationCategories: [:],
                topAttentionSummaries: [],
                aiPromptContext: ""
            ),
            upstreamLatencyMs: 120
        )

        let seeded = controller.ingestLeidosBriefingWeather(bundle)
        #expect(seeded == 2)
        #expect(controller.airmassOverlayRevision > prevRev)
        #expect(controller.airmassSummary.stationReportCount >= 1)
        #expect(controller.airmassSummary.advisoryCount >= 1)
        #expect(controller.airmassSummary.primarySource == "Briefing")

        let stnData = try #require(controller.airmassStationsGeoJson(nowUtcS: nowUtcS).data(using: .utf8))
        let stnFc = try #require(try JSONSerialization.jsonObject(with: stnData) as? [String: Any])
        let stnFeats = try #require(stnFc["features"] as? [[String: Any]])
        let kn51Props = try #require(stnFeats.first?["properties"] as? [String: Any])
        #expect((kn51Props["flight_cat"] as? String) == "UNKNOWN")
        #expect((kn51Props["stale"] as? Bool) == true)
        #expect(kn51Props["age_s"] is NSNull)

        let advData = try #require(controller.airmassAdvisoriesGeoJson(nowUtcS: nowUtcS, allAltitudes: true).data(using: .utf8))
        let advFc = try #require(try JSONSerialization.jsonObject(with: advData) as? [String: Any])
        let advFeats = try #require(advFc["features"] as? [[String: Any]])
        #expect(advFeats.count == 1)
        let advProps = try #require(advFeats.first?["properties"] as? [String: Any])
        #expect(advProps["advisory_type"] as? String == "sigmet")
        #expect(advProps["base_ft"] as? Int == 3_000)
    }
}
