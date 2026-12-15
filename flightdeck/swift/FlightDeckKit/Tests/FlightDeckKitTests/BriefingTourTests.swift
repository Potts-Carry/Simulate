import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Briefing Guided Tour & Rust FFI Bridge")
struct BriefingTourTests {
    private static func sampleNgb() -> [String: Any] {
        [
            "ddntm": [
                "closedUnsafeNotam": [[
                    "location": "EWR",
                    "notamRecord": [[
                        "notamLocation": "EWR",
                        "notamNumber": "12/069",
                        "notamKeyword": "RWY_NOTAM_KEYWORD",
                        "encodedText": "!EWR 12/069 EWR RWY 11/29 CLSD UNSAFE LASER FIRE MILITARY PROHIBITED",
                        "plainText": "Newark RWY 11/29 closed unsafe due to construction and laser activity.",
                    ]],
                ]],
            ],
            "metar": [
                "isEmpty": false,
                "metarSection": [[
                    "metars": [[
                        "airportId": "KAGC",
                        "geometry": ["location": ["latitude": 40.3544, "longitude": -79.9302]],
                        "currentMetar": [
                            "condition": "LIFR",
                            "text": ["encodedText": "KAGC 141853Z 27010KT 1/2SM FG OVC002"],
                        ],
                    ]],
                ]],
            ],
        ]
    }

    @Test("Rust FFI bridge parses NGB, anchors route, validates GeoJSON selection, and executes tools")
    func rustBridgeRoundTrip() throws {
        let ctx = NgbParseContext(keyAirports: ["KEWR", "KAGC"], flightRules: .ifr)
        let items = LeidosNgbParser.parseAttentionItems(from: Self.sampleNgb(), context: ctx)
        #expect(items.count == 2)
        #expect(items.contains { $0.id == "!EWR 12/069" && $0.severity == .warning })

        let route = [
            BriefingRouteWaypoint(ident: "KEWR", latitudeDeg: 40.6895, longitudeDeg: -74.1745),
            BriefingRouteWaypoint(ident: "KAGC", latitudeDeg: 40.3544, longitudeDeg: -79.9302),
        ]
        let planned = try #require(
            BriefingRustBridge.planTourBundle(
                briefingId: "test-1",
                title: "KEWR → KAGC",
                items: items,
                route: route,
                keyAirports: ["KEWR", "KAGC"],
                cruiseAltitudeFt: 6_500,
                maxCandidates: 16,
                sessionPtr: nil
            )
        )
        #expect(planned.promptBundle.shortKeys == ["B1", "B2"])
        #expect(planned.promptBundle.fallbackTour.stops.count == 2)

        let geoJson = BriefingGeoJsonBuilder.buildGeoJson(
            items: items,
            visibleGroups: Set(BriefingFilterGroup.allCases),
            selectedItemIds: ["metar-KAGC"]
        )
        let data = try #require(geoJson.data(using: .utf8))
        let root = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
        let features = try #require(root["features"] as? [[String: Any]])
        let kAgcFeature = features.first {
            ($0["properties"] as? [String: Any])?["item_id"] as? String == "metar-KAGC"
        }
        let props = try #require(kAgcFeature?["properties"] as? [String: Any])
        #expect(props["is_selected"] as? Bool == true)
        #expect(props["selected"] as? Bool == true)

        let qa = BriefingRustBridge.deterministicQa(
            projected: planned.projected,
            keyMappings: planned.promptBundle.keyMappings,
            question: "Which runway is closed at EWR?"
        )
        #expect(qa.focusedItemId == "!EWR 12/069")
    }

    @Test("Mock LLM backend strips hallucinations, restores omitted warnings, and falls back on error")
    func routerValidationAndFallback() async throws {
        let ctx = NgbParseContext(keyAirports: ["KEWR", "KAGC"], flightRules: .ifr)
        let items = LeidosNgbParser.parseAttentionItems(from: Self.sampleNgb(), context: ctx)
        let planned = try #require(
            BriefingRustBridge.planTourBundle(
                briefingId: "test-2",
                title: "KEWR → KAGC",
                items: items,
                route: [],
                keyAirports: ["KEWR", "KAGC"],
                cruiseAltitudeFt: nil
            )
        )

        // Case 1: Model omits B2 (LIFR METAR warning) and hallucinates B99.
        let leakyJson = """
        {
          "overallBriefing": "Runway 11/29 closed at Newark.",
          "stops": [{
            "phase": "departure",
            "title": "Newark RWY 11/29 CLSD",
            "pilotTakeaway": "Plan departure around RWY 11/29 closure.",
            "itemIds": ["B1", "B99", "!FAKE 9/999"],
            "cameraPreset": "runwayDetail"
          }]
        }
        """
        let router = BriefingBackendRouter(
            externalBackendProvider: { nil },
            onDeviceBackend: MockTourBackend(result: .success(leakyJson))
        )
        let grounded = await router.generateValidatedTour(
            title: "KEWR → KAGC",
            promptBundle: planned.promptBundle,
            projected: planned.projected
        )
        #expect(grounded.provenance == .appleFoundationModel)
        let stopIds = grounded.stops.flatMap(\.itemIds)
        #expect(stopIds.contains("!EWR 12/069"))
        #expect(stopIds.contains("metar-KAGC"))
        #expect(!stopIds.contains("B99"))
        #expect(!stopIds.contains("!FAKE 9/999"))

        // Case 2: Failing backend cascades seamlessly to deterministic Rust tour without throwing.
        let failRouter = BriefingBackendRouter(
            externalBackendProvider: { nil },
            onDeviceBackend: MockTourBackend(
                result: .failure(NSError(domain: "Test", code: 42, userInfo: [NSLocalizedDescriptionKey: "Simulated timeout"]))
            )
        )
        let fallback = await failRouter.generateValidatedTour(
            title: "KEWR → KAGC",
            promptBundle: planned.promptBundle,
            projected: planned.projected
        )
        #expect(fallback.provenance == .deterministic)
        #expect(fallback.stops.count == 2)
        #expect(fallback.fallbackReason?.contains("Simulated timeout") == true)
    }

    @Test("OpenAI-compatible backend URL normalization and tool bridge formatting")
    func openAIBackendHelpers() throws {
        let url1 = OpenAICompatibleBriefingBackend.chatCompletionsURL(from: "http://127.0.0.1:11434/v1")
        #expect(url1?.absoluteString == "http://127.0.0.1:11434/v1/chat/completions")

        let ctx = NgbParseContext(keyAirports: ["KEWR"], flightRules: .ifr)
        let items = LeidosNgbParser.parseAttentionItems(from: Self.sampleNgb(), context: ctx)
        let planned = try #require(
            BriefingRustBridge.planTourBundle(
                briefingId: "test-oai",
                title: "KEWR",
                items: items,
                route: [],
                keyAirports: ["KEWR"],
                cruiseAltitudeFt: nil
            )
        )
        let bridge = BriefingToolBridge.rustBacked(
            projected: planned.projected,
            keyMappings: planned.promptBundle.keyMappings
        )
        let resp = OpenAICompatibleBriefingBackend.dispatchOpenAITool(
            name: "focus_briefing_item",
            argumentsJson: #"{"itemId":"B1","cameraPreset":"runwayDetail"}"#,
            toolBridge: bridge
        )
        #expect(resp.focusedItemId == "!EWR 12/069")
        #expect(resp.focusedPreset == .runwayDetail)
    }

    #if canImport(FoundationModels) && os(macOS)
    @available(macOS 26.0, *)
    @Test("On-device Apple Foundation Model tolerates aviation terms and produces Rust-grounded tour when available")
    func appleFoundationModelLiveSmokeIfAvailable() async throws {
        let backend = AppleFoundationModelsBackend()
        guard await backend.isAvailable else { return }

        let ctx = NgbParseContext(keyAirports: ["KEWR", "KAGC"], flightRules: .ifr)
        let items = LeidosNgbParser.parseAttentionItems(from: Self.sampleNgb(), context: ctx)
        let planned = try #require(
            BriefingRustBridge.planTourBundle(
                briefingId: "smoke-fm",
                title: "KEWR → KAGC",
                items: items,
                route: [],
                keyAirports: ["KEWR", "KAGC"],
                cruiseAltitudeFt: 5_500
            )
        )
        let router = BriefingBackendRouter(
            externalBackendProvider: { nil },
            onDeviceBackend: backend
        )
        let tour = await router.generateValidatedTour(
            title: "KEWR → KAGC",
            promptBundle: planned.promptBundle,
            projected: planned.projected
        )
        #expect(!tour.stops.isEmpty)
        let covered = Set(tour.stops.flatMap(\.itemIds))
        #expect(covered.contains("!EWR 12/069"))
        #expect(covered.contains("metar-KAGC"))
    }
    #endif
}

private struct MockTourBackend: BriefingLLMBackend {
    let provenance: BriefingTourProvenance = .appleFoundationModel
    let result: Result<String, Error>

    var isAvailable: Bool {
        get async { true }
    }

    func prewarm() async {}

    func generateStructuredTour(promptBundle: BriefingPlanPromptBundle) async throws -> String {
        try result.get()
    }

    func answerWithTools(
        question: String,
        promptBundle: BriefingPlanPromptBundle,
        toolBridge: BriefingToolBridge
    ) async throws -> BriefingAssistantResponse {
        BriefingAssistantResponse(answerText: try result.get(), provenance: provenance)
    }
}
