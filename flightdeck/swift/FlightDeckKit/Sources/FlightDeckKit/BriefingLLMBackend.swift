import Foundation

/// Synchronous/async bridge passed to LLM backends to invoke Rust `BriefingToolExecutor`.
public struct BriefingToolBridge: Sendable {
    public let executeTool: @Sendable (_ toolRequestJson: Data) -> BriefingToolResponse

    public init(executeTool: @escaping @Sendable (_ toolRequestJson: Data) -> BriefingToolResponse) {
        self.executeTool = executeTool
    }

    public static func rustBacked(
        projected: [BriefingProjectedItem],
        keyMappings: [BriefingShortKeyMapping],
        sessionProvider: @escaping @Sendable () -> OpaquePointer? = { nil }
    ) -> BriefingToolBridge {
        BriefingToolBridge { toolRequestJson in
            BriefingRustBridge.executeTool(
                projected: projected,
                keyMappings: keyMappings,
                toolRequestJson: toolRequestJson,
                sessionPtr: sessionProvider()
            )
        }
    }
}

/// Pluggable AI inference backend protocol for briefing tour planning and interactive Q&A.
/// Every structured tour returned from any backend MUST still pass Rust `validate_and_ground_tour`.
public protocol BriefingLLMBackend: Sendable {
    var provenance: BriefingTourProvenance { get }
    var isAvailable: Bool { get async }
    func prewarm() async
    func generateStructuredTour(promptBundle: BriefingPlanPromptBundle) async throws -> String
    func answerWithTools(
        question: String,
        promptBundle: BriefingPlanPromptBundle,
        toolBridge: BriefingToolBridge
    ) async throws -> BriefingAssistantResponse
}

/// Cascading router selecting External/Local OpenAI-compatible backend (when enabled) ->
/// Apple Foundation Models (when available) -> Rust deterministic fallback, validating every
/// structured output through Rust `validate_and_ground_tour`.
public final class BriefingBackendRouter: Sendable {
    private let externalBackendProvider: @Sendable () -> (any BriefingLLMBackend)?
    private let onDeviceBackend: (any BriefingLLMBackend)?

    public init(
        externalBackendProvider: @escaping @Sendable () -> (any BriefingLLMBackend)?,
        onDeviceBackend: (any BriefingLLMBackend)? = BriefingBackendRouter.defaultOnDeviceBackend()
    ) {
        self.externalBackendProvider = externalBackendProvider
        self.onDeviceBackend = onDeviceBackend
    }

    public static func defaultOnDeviceBackend() -> (any BriefingLLMBackend)? {
        #if canImport(FoundationModels)
        if #available(iOS 26.0, macOS 26.0, visionOS 26.0, *) {
            return AppleFoundationModelsBackend()
        }
        #endif
        return nil
    }

    /// Prewarms active AI runtime(s) while network requests are in flight.
    public func prewarm() async {
        if let external = externalBackendProvider(), await external.isAvailable {
            await external.prewarm()
        }
        if let onDevice = onDeviceBackend, await onDevice.isAvailable {
            await onDevice.prewarm()
        }
    }

    /// Generates a validated chronological tour, never blocking or throwing on model errors.
    public func generateValidatedTour(
        title: String,
        promptBundle: BriefingPlanPromptBundle,
        projected: [BriefingProjectedItem]
    ) async -> BriefingFlightTour {
        let candidates = orderedBackends()
        var lastFailure: String?

        for backend in candidates {
            guard await backend.isAvailable else { continue }
            do {
                let rawJson = try await backend.generateStructuredTour(promptBundle: promptBundle)
                if let validated = BriefingRustBridge.validateAndGroundTour(
                    briefingId: promptBundle.briefingId,
                    title: title,
                    provenance: backend.provenance,
                    rawTourJson: rawJson,
                    keyMappings: promptBundle.keyMappings,
                    projected: projected
                ) {
                    return validated
                }
                lastFailure = "\(backend.provenance.displayBadge) returned malformed JSON."
            } catch {
                lastFailure = "\(backend.provenance.displayBadge): \(error.localizedDescription)"
            }
        }

        let fallback = promptBundle.fallbackTour
        return BriefingFlightTour(
            briefingId: fallback.briefingId,
            provenance: .deterministic,
            overallBriefing: fallback.overallBriefing,
            stops: fallback.stops,
            fallbackReason: lastFailure ?? fallback.fallbackReason
        )
    }

    /// Answers a pilot question using active tool-calling LLM backend or Rust deterministic Q&A.
    public func answerQuestion(
        question: String,
        promptBundle: BriefingPlanPromptBundle,
        projected: [BriefingProjectedItem],
        toolBridge: BriefingToolBridge,
        sessionPtrProvider: @escaping @Sendable () -> OpaquePointer? = { nil }
    ) async -> BriefingAssistantResponse {
        for backend in orderedBackends() {
            guard await backend.isAvailable else { continue }
            do {
                return try await backend.answerWithTools(
                    question: question,
                    promptBundle: promptBundle,
                    toolBridge: toolBridge
                )
            } catch {
                continue
            }
        }

        let deterministic = BriefingRustBridge.deterministicQa(
            projected: projected,
            keyMappings: promptBundle.keyMappings,
            question: question,
            sessionPtr: sessionPtrProvider()
        )
        return BriefingAssistantResponse(
            answerText: deterministic.text,
            provenance: .deterministic,
            focusedItemId: deterministic.focusedItemId,
            focusedPreset: nil,
            citedItemIds: deterministic.referencedItemIds
        )
    }

    private func orderedBackends() -> [any BriefingLLMBackend] {
        var list: [any BriefingLLMBackend] = []
        if let ext = externalBackendProvider() {
            list.append(ext)
        }
        if let onDevice = onDeviceBackend {
            list.append(onDevice)
        }
        return list
    }
}
