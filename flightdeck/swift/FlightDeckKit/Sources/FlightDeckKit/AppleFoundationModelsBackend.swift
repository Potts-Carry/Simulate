import Foundation

#if canImport(FoundationModels)
import FoundationModels

/// Apple on-device Foundation Models inference backend (`iOS 26+` / `macOS 26+` / `visionOS 26+`).
/// Uses `.permissiveContentTransformations` so standard aviation terms (`UNSAFE`, `LASER`, `FIRE`,
/// `MILITARY`, `PROHIBITED`) never trip general safety filters, enforces Rust short-key `B1..Bn`
/// constrained decoding via `DynamicGenerationSchema`, and forwards tool calls directly to Rust.
@available(iOS 26.0, macOS 26.0, visionOS 26.0, *)
public final class AppleFoundationModelsBackend: BriefingLLMBackend, @unchecked Sendable {
    public let provenance: BriefingTourProvenance = .appleFoundationModel
    private let state = AppleFMStateActor()

    public init() {}

    public var isAvailable: Bool {
        get async {
            await state.checkAvailability()
        }
    }

    public func prewarm() async {
        await state.prewarm()
    }

    public func generateStructuredTour(promptBundle: BriefingPlanPromptBundle) async throws -> String {
        try await state.generateStructuredTour(promptBundle: promptBundle)
    }

    public func answerWithTools(
        question: String,
        promptBundle: BriefingPlanPromptBundle,
        toolBridge: BriefingToolBridge
    ) async throws -> BriefingAssistantResponse {
        try await state.answerWithTools(
            question: question,
            promptBundle: promptBundle,
            toolBridge: toolBridge
        )
    }
}

@available(iOS 26.0, macOS 26.0, visionOS 26.0, *)
private actor AppleFMStateActor {
    private var prewarmedSession: LanguageModelSession?

    func makeModel() -> SystemLanguageModel {
        SystemLanguageModel(useCase: .general, guardrails: .permissiveContentTransformations)
    }

    func checkAvailability() -> Bool {
        makeModel().isAvailable
    }

    func prewarm() {
        let model = makeModel()
        guard model.isAvailable else { return }
        if prewarmedSession == nil {
            prewarmedSession = LanguageModelSession(model: model)
        }
        prewarmedSession?.prewarm()
    }

    func generateStructuredTour(promptBundle: BriefingPlanPromptBundle) async throws -> String {
        let model = makeModel()
        guard model.isAvailable else {
            throw NSError(
                domain: "AppleFoundationModelsBackend",
                code: 1,
                userInfo: [NSLocalizedDescriptionKey: "Apple Foundation Model unavailable on this device."]
            )
        }

        let schema = try Self.buildTourGenerationSchema(shortKeys: promptBundle.shortKeys)
        let budgetedPrompt = await Self.fitPromptToContextBudget(
            promptBundle.userPrompt,
            instructions: promptBundle.systemInstructions,
            model: model
        )
        let session = LanguageModelSession(
            model: model,
            instructions: promptBundle.systemInstructions
        )
        prewarmedSession = session

        let options = GenerationOptions(samplingMode: .greedy, maximumResponseTokens: 768)
        let response = try await session.respond(to: budgetedPrompt, schema: schema, options: options)
        return response.content.jsonString
    }

    func answerWithTools(
        question: String,
        promptBundle: BriefingPlanPromptBundle,
        toolBridge: BriefingToolBridge
    ) async throws -> BriefingAssistantResponse {
        let model = makeModel()
        guard model.isAvailable else {
            throw NSError(
                domain: "AppleFoundationModelsBackend",
                code: 1,
                userInfo: [NSLocalizedDescriptionKey: "Apple Foundation Model unavailable on this device."]
            )
        }

        let tracker = ToolFocusTracker()
        let tools: [any Tool] = [
            QueryBriefingItemsFMTool(toolBridge: toolBridge),
            FocusBriefingItemFMTool(toolBridge: toolBridge, tracker: tracker),
            InspectAirportRunwaysFMTool(toolBridge: toolBridge),
        ]
        let factSummary = promptBundle.factSheet.isEmpty
            ? promptBundle.fallbackTour.overallBriefing
            : promptBundle.factSheet
        let fullInstructions = """
        You are a flight briefing copilot. Answer concisely in standard English aviation \
        phraseology using the verified Fact Sheet below and call tools when drilling into details. \
        Call focus_briefing_item when citing a specific closed runway, TFR/SFRA, or LIFR airport.
        \(factSummary)
        """
        let options = GenerationOptions(samplingMode: .greedy, maximumResponseTokens: 420)
        do {
            // Always use a fresh bounded session per question so multi-turn Q&A never overflows the 3B context window.
            let session = LanguageModelSession(model: model, tools: tools, instructions: fullInstructions)
            let response = try await session.respond(to: question, options: options)
            let snapshot = await tracker.snapshot()
            return BriefingAssistantResponse(
                answerText: response.content.trimmingCharacters(in: .whitespacesAndNewlines),
                provenance: .appleFoundationModel,
                focusedItemId: snapshot.focusedItemId,
                focusedPreset: snapshot.focusedPreset,
                citedItemIds: snapshot.citedIds
            )
        } catch {
            // Retry once with an ultra-compact instructions window before cascading to Rust deterministic Q&A.
            let compactInstructions = "Flight briefing copilot. English aviation phraseology only.\n\(String(factSummary.prefix(550)))"
            let compactSession = LanguageModelSession(model: model, tools: tools, instructions: compactInstructions)
            let retryResp = try await compactSession.respond(to: String(question.prefix(240)), options: options)
            let snapshot = await tracker.snapshot()
            return BriefingAssistantResponse(
                answerText: retryResp.content.trimmingCharacters(in: .whitespacesAndNewlines),
                provenance: .appleFoundationModel,
                focusedItemId: snapshot.focusedItemId,
                focusedPreset: snapshot.focusedPreset,
                citedItemIds: snapshot.citedIds
            )
        }
    }

    private static func fitPromptToContextBudget(
        _ prompt: String,
        instructions: String,
        model: SystemLanguageModel
    ) async -> String {
        let lines = prompt.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        guard lines.count > 4 else { return prompt }

        if #available(iOS 26.4, macOS 26.4, visionOS 26.4, *) {
            var count = lines.count
            while count > 4 {
                let candidate = lines.prefix(count).joined(separator: "\n")
                if let tokens = try? await model.tokenCount(for: Instructions(instructions)),
                   let promptTokens = try? await model.tokenCount(for: Prompt(candidate)),
                   tokens + promptTokens <= 3000 {
                    return candidate
                }
                count = max(4, count - 2)
            }
        }
        // Fallback budget for 26.0..<26.4 (~3.2 chars/token heuristic capped near 9,000 chars).
        if prompt.count <= 9_000 { return prompt }
        var accumulated = ""
        for line in lines {
            if accumulated.count + line.count + 1 > 9_000 { break }
            accumulated += accumulated.isEmpty ? line : "\n\(line)"
        }
        return accumulated.isEmpty ? String(prompt.prefix(9_000)) : accumulated
    }

    private static func buildTourGenerationSchema(shortKeys: [String]) throws -> GenerationSchema {
        let keys = shortKeys.isEmpty ? ["B1"] : shortKeys
        let keySchema = DynamicGenerationSchema(
            name: "BriefingShortKey",
            description: "Valid candidate key (B1..Bn) from the briefing list",
            anyOf: keys
        )
        let phaseSchema = DynamicGenerationSchema(
            name: "BriefingFlightPhase",
            anyOf: ["departure", "climb", "enroute", "descent", "approach", "destination"]
        )
        let presetSchema = DynamicGenerationSchema(
            name: "BriefingCameraPreset",
            anyOf: ["runwayDetail", "corridor3D", "airspaceOverview", "weatherWide"]
        )
        let stopSchema = DynamicGenerationSchema(
            name: "BriefingTourStopDraft",
            properties: [
                DynamicGenerationSchema.Property(
                    name: "phase",
                    schema: phaseSchema
                ),
                DynamicGenerationSchema.Property(
                    name: "title",
                    description: "Concise English stop headline (max 8 words)",
                    schema: DynamicGenerationSchema(type: String.self)
                ),
                DynamicGenerationSchema.Property(
                    name: "pilotTakeaway",
                    description: "Standard English aviation phraseology takeaway",
                    schema: DynamicGenerationSchema(type: String.self)
                ),
                DynamicGenerationSchema.Property(
                    name: "itemIds",
                    schema: DynamicGenerationSchema(arrayOf: keySchema, minimumElements: 1)
                ),
                DynamicGenerationSchema.Property(
                    name: "cameraPreset",
                    schema: presetSchema
                ),
            ]
        )
        let rootSchema = DynamicGenerationSchema(
            name: "BriefingTourDraftResponse",
            properties: [
                DynamicGenerationSchema.Property(
                    name: "overallBriefing",
                    description: "Concise executive summary in English aviation phraseology",
                    schema: DynamicGenerationSchema(type: String.self)
                ),
                DynamicGenerationSchema.Property(
                    name: "stops",
                    schema: DynamicGenerationSchema(
                        arrayOf: stopSchema,
                        minimumElements: 1,
                        maximumElements: min(max(keys.count, 1), 10)
                    )
                ),
            ]
        )
        return try GenerationSchema(root: rootSchema, dependencies: [])
    }
}

@available(iOS 26.0, macOS 26.0, visionOS 26.0, *)
private actor ToolFocusTracker {
    var focusedItemId: String?
    var focusedPreset: BriefingCameraPreset?
    var citedIds: [String] = []

    func record(itemId: String?, preset: BriefingCameraPreset?) {
        guard let itemId else { return }
        focusedItemId = itemId
        if let preset {
            focusedPreset = preset
        }
        if !citedIds.contains(itemId) {
            citedIds.append(itemId)
        }
    }

    func snapshot() -> (focusedItemId: String?, focusedPreset: BriefingCameraPreset?, citedIds: [String]) {
        (focusedItemId, focusedPreset, citedIds)
    }
}

@available(iOS 26.0, macOS 26.0, visionOS 26.0, *)
private struct QueryBriefingItemsFMTool: Tool {
    let name = "query_briefing_items"
    let description = "Filter active briefing NOTAMs, TFRs, and weather items by phase, category, severity, keyword, or altitude."
    let toolBridge: BriefingToolBridge

    @Generable
    struct Arguments {
        @Guide(description: "Optional flight phase: departure, climb, enroute, descent, approach, or destination")
        var phase: String?
        @Guide(description: "Optional category: tfr, closed, notam, weather, metar, taf, pirep")
        var category: String?
        @Guide(description: "Optional minimum severity: warning, caution, advisory")
        var minSeverity: String?
        @Guide(description: "Optional ICAO airport code or keyword (e.g. KEWR, RWY, ICE)")
        var keyword: String?
        @Guide(description: "Optional altitude in feet MSL")
        var altitudeFt: Int?
    }

    func call(arguments: Arguments) async throws -> String {
        var payload: [String: Any] = ["tool": "query_briefing_items"]
        if let phase = arguments.phase { payload["phase"] = phase }
        if let category = arguments.category { payload["category"] = category }
        if let minSeverity = arguments.minSeverity { payload["minSeverity"] = minSeverity }
        if let keyword = arguments.keyword { payload["keyword"] = keyword }
        if let altitudeFt = arguments.altitudeFt { payload["altitudeFt"] = altitudeFt }
        let data = (try? JSONSerialization.data(withJSONObject: payload)) ?? Data()
        return toolBridge.executeTool(data).outputText
    }
}

@available(iOS 26.0, macOS 26.0, visionOS 26.0, *)
private struct FocusBriefingItemFMTool: Tool {
    let name = "focus_briefing_item"
    let description = "Fly the cockpit map to a specific briefing item short key (B1..Bn) or NOTAM id."
    let toolBridge: BriefingToolBridge
    let tracker: ToolFocusTracker

    @Generable
    struct Arguments {
        @Guide(description: "Short key (e.g. B1) or canonical item id")
        var itemId: String
        @Guide(description: "Optional camera preset: runwayDetail, corridor3D, airspaceOverview, or weatherWide")
        var cameraPreset: String?
    }

    func call(arguments: Arguments) async throws -> String {
        var payload: [String: Any] = [
            "tool": "focus_briefing_item",
            "itemId": arguments.itemId,
        ]
        if let preset = arguments.cameraPreset { payload["cameraPreset"] = preset }
        let data = (try? JSONSerialization.data(withJSONObject: payload)) ?? Data()
        let resp = toolBridge.executeTool(data)
        await tracker.record(itemId: resp.focusedItemId, preset: resp.focusedPreset)
        return resp.outputText
    }
}

@available(iOS 26.0, macOS 26.0, visionOS 26.0, *)
private struct InspectAirportRunwaysFMTool: Tool {
    let name = "inspect_airport_runways"
    let description = "Inspect surveyed runways and airport NOTAMs for an ICAO or FAA identifier."
    let toolBridge: BriefingToolBridge

    @Generable
    struct Arguments {
        @Guide(description: "Airport identifier (e.g. KEWR, KAGC)")
        var airportCode: String
    }

    func call(arguments: Arguments) async throws -> String {
        let payload: [String: Any] = [
            "tool": "inspect_airport_runways",
            "airportCode": arguments.airportCode,
        ]
        let data = (try? JSONSerialization.data(withJSONObject: payload)) ?? Data()
        return toolBridge.executeTool(data).outputText
    }
}
#endif
