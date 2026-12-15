import Foundation

/// Pure `URLSession` iOS 17+ client for any OpenAI-compatible Chat Completions endpoint
/// (cloud APIs, Ollama, LM Studio, or MLX OpenAI server).
public final class OpenAICompatibleBriefingBackend: BriefingLLMBackend, @unchecked Sendable {
    public let provenance: BriefingTourProvenance = .externalLlm
    private let config: BriefingExternalLLMConfig
    private let session: URLSession

    public init(config: BriefingExternalLLMConfig, session: URLSession = .shared) {
        self.config = config
        self.session = session
    }

    public var isAvailable: Bool {
        config.isConfigured
    }

    public func prewarm() async {}

    public func generateStructuredTour(promptBundle: BriefingPlanPromptBundle) async throws -> String {
        let schemaObj = (try? JSONSerialization.jsonObject(with: promptBundle.jsonSchemaData)) ?? [:]
        let payload: [String: Any] = [
            "model": config.model,
            "temperature": 0.0,
            "messages": [
                ["role": "system", "content": promptBundle.systemInstructions],
                ["role": "user", "content": promptBundle.userPrompt],
            ],
            "response_format": [
                "type": "json_schema",
                "json_schema": [
                    "name": "briefing_flight_tour",
                    "strict": true,
                    "schema": schemaObj,
                ],
            ],
        ]
        let responseJson = try await postChatCompletions(payload: payload)
        guard let choice = (responseJson["choices"] as? [[String: Any]])?.first,
              let message = choice["message"] as? [String: Any],
              let content = message["content"] as? String else {
            throw NSError(
                domain: "OpenAICompatibleBriefingBackend",
                code: 2,
                userInfo: [NSLocalizedDescriptionKey: "Missing message content in OpenAI response."]
            )
        }
        return content
    }

    public func answerWithTools(
        question: String,
        promptBundle: BriefingPlanPromptBundle,
        toolBridge: BriefingToolBridge
    ) async throws -> BriefingAssistantResponse {
        var messages: [[String: Any]] = [
            [
                "role": "system",
                "content": """
                You are a flight briefing assistant using standard English aviation phraseology. \
                Inspect items via tools before citing NOTAMs/TFRs/runways, and call focus_briefing_item \
                whenever the pilot asks about a specific hazard or airport runway so the map flies there.
                Verified Fact Sheet:
                \(promptBundle.factSheet.isEmpty ? promptBundle.fallbackTour.overallBriefing : promptBundle.factSheet)
                """,
            ],
            ["role": "user", "content": question],
        ]

        var focusedItemId: String?
        var focusedPreset: BriefingCameraPreset?
        var citedIds: [String] = []

        for _ in 0..<4 {
            let payload: [String: Any] = [
                "model": config.model,
                "temperature": 0.1,
                "messages": messages,
                "tools": Self.makeToolDefinitions(),
                "tool_choice": "auto",
            ]
            let responseJson = try await postChatCompletions(payload: payload)
            guard let choice = (responseJson["choices"] as? [[String: Any]])?.first,
                  let assistantMsg = choice["message"] as? [String: Any] else {
                break
            }
            messages.append(assistantMsg)

            if let toolCalls = assistantMsg["tool_calls"] as? [[String: Any]], !toolCalls.isEmpty {
                for call in toolCalls {
                    let callId = (call["id"] as? String) ?? UUID().uuidString
                    let fn = call["function"] as? [String: Any]
                    let fnName = (fn?["name"] as? String) ?? ""
                    let argsStr = (fn?["arguments"] as? String) ?? "{}"
                    let toolResp = Self.dispatchOpenAITool(
                        name: fnName,
                        argumentsJson: argsStr,
                        toolBridge: toolBridge
                    )
                    if let fid = toolResp.focusedItemId {
                        focusedItemId = fid
                        if !citedIds.contains(fid) { citedIds.append(fid) }
                    }
                    if let preset = toolResp.focusedPreset {
                        focusedPreset = preset
                    }
                    messages.append([
                        "role": "tool",
                        "tool_call_id": callId,
                        "content": toolResp.outputText,
                    ])
                }
                continue
            }

            if let answer = assistantMsg["content"] as? String, !answer.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                return BriefingAssistantResponse(
                    answerText: answer.trimmingCharacters(in: .whitespacesAndNewlines),
                    provenance: .externalLlm,
                    focusedItemId: focusedItemId,
                    focusedPreset: focusedPreset,
                    citedItemIds: citedIds
                )
            }
            break
        }

        throw NSError(
            domain: "OpenAICompatibleBriefingBackend",
            code: 3,
            userInfo: [NSLocalizedDescriptionKey: "No final answer received after tool loop."]
        )
    }

    private func postChatCompletions(payload: [String: Any]) async throws -> [String: Any] {
        let endpoint = Self.chatCompletionsURL(from: config.baseURLString)
        guard let url = endpoint else {
            throw NSError(
                domain: "OpenAICompatibleBriefingBackend",
                code: 1,
                userInfo: [NSLocalizedDescriptionKey: "Invalid OpenAI-compatible base URL."]
            )
        }
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.timeoutInterval = 25
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if !config.apiKey.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            request.setValue("Bearer \(config.apiKey.trimmingCharacters(in: .whitespacesAndNewlines))", forHTTPHeaderField: "Authorization")
        }
        request.httpBody = try JSONSerialization.data(withJSONObject: payload)
        let (data, response) = try await session.data(for: request)
        guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            let code = (response as? HTTPURLResponse)?.statusCode ?? 0
            throw NSError(
                domain: "OpenAICompatibleBriefingBackend",
                code: code,
                userInfo: [NSLocalizedDescriptionKey: "HTTP \(code) from external LLM endpoint."]
            )
        }
        guard let json = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw NSError(
                domain: "OpenAICompatibleBriefingBackend",
                code: 4,
                userInfo: [NSLocalizedDescriptionKey: "Non-JSON response from LLM endpoint."]
            )
        }
        return json
    }

    static func chatCompletionsURL(from baseString: String) -> URL? {
        let trimmed = baseString.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: trimmed), url.scheme != nil else { return nil }
        if url.path.hasSuffix("/chat/completions") {
            return url
        }
        return url.appendingPathComponent("chat/completions")
    }

    static func dispatchOpenAITool(
        name: String,
        argumentsJson: String,
        toolBridge: BriefingToolBridge
    ) -> BriefingToolResponse {
        var args = (try? JSONSerialization.jsonObject(with: Data(argumentsJson.utf8)) as? [String: Any]) ?? [:]
        args["tool"] = name
        guard let data = try? JSONSerialization.data(withJSONObject: args) else {
            return BriefingToolResponse(outputText: "Invalid arguments", focusedItemId: nil, focusedPreset: nil)
        }
        return toolBridge.executeTool(data)
    }

    private static func makeToolDefinitions() -> [[String: Any]] {
        [
        [
            "type": "function",
            "function": [
                "name": "query_briefing_items",
                "description": "Filter active NOTAMs, TFRs, and weather items by phase, category, severity, keyword, or altitude.",
                "parameters": [
                    "type": "object",
                    "properties": [
                        "phase": ["type": "string"],
                        "category": ["type": "string"],
                        "minSeverity": ["type": "string"],
                        "keyword": ["type": "string"],
                        "altitudeFt": ["type": "integer"],
                    ],
                ],
            ],
        ],
        [
            "type": "function",
            "function": [
                "name": "focus_briefing_item",
                "description": "Focus the 3D cockpit map on a specific briefing item or short key (B1..Bn).",
                "parameters": [
                    "type": "object",
                    "required": ["itemId"],
                    "properties": [
                        "itemId": ["type": "string"],
                        "cameraPreset": ["type": "string"],
                    ],
                ],
            ],
        ],
        [
            "type": "function",
            "function": [
                "name": "inspect_airport_runways",
                "description": "Retrieve surveyed runways and airport NOTAMs for an ICAO/FAA identifier.",
                "parameters": [
                    "type": "object",
                    "required": ["airportCode"],
                    "properties": [
                        "airportCode": ["type": "string"],
                    ],
                ],
            ],
        ],
        ]
    }
}
