import Foundation

/// Chronological flight phase for guided briefing tour stops.
public enum BriefingFlightPhase: String, Codable, Equatable, Sendable {
    case departure
    case climb
    case enroute
    case descent
    case approach
    case destination

    public var shortTag: String {
        switch self {
        case .departure: "DEP"
        case .climb: "CLB"
        case .enroute: "ENR"
        case .descent: "DES"
        case .approach: "APP"
        case .destination: "DEST"
        }
    }
}

/// Semantic 3D camera framing preset solved deterministically by the host viewport.
public enum BriefingCameraPreset: String, Codable, Equatable, Sendable {
    case runwayDetail
    case corridor3D
    case airspaceOverview
    case weatherWide
}

/// Origin of a `BriefingFlightTour`.
public enum BriefingTourProvenance: String, Codable, Equatable, Sendable {
    case deterministic
    case appleFoundationModel
    case externalLlm

    public var displayBadge: String {
        switch self {
        case .appleFoundationModel: "Apple FM"
        case .externalLlm: "External LLM"
        case .deterministic: "Deterministic"
        }
    }
}

/// Spatial anchor resolved in Rust for a briefing item.
public struct BriefingStopAnchor: Codable, Equatable, Sendable {
    public let latitudeDeg: Double
    public let longitudeDeg: Double
    public let radiusNm: Double?
    public let preferredBearingDeg: Double?
    public let isRunwayAnchor: Bool
    public let matchedRunwayLabel: String?
}

/// Single guided stop along the flight briefing tour.
public struct BriefingTourStop: Codable, Equatable, Identifiable, Sendable {
    public let id: String
    public let phase: BriefingFlightPhase
    public let title: String
    public let pilotTakeaway: String
    public let itemIds: [String]
    public let maxSeverity: BriefingSeverity
    public let factualBadges: [String]
    public let focusLatitudeDeg: Double?
    public let focusLongitudeDeg: Double?
    public let focusRadiusNm: Double?
    public let preferredBearingDeg: Double?
    public let cameraPreset: BriefingCameraPreset
    public let alongTrackNm: Double?
    public let focusBounds: [Double]?
    public let forceNorthUp: Bool
    public let subHighlightLabels: [String]
}

/// Complete ordered flight briefing tour.
public struct BriefingFlightTour: Codable, Equatable, Sendable {
    public let briefingId: String
    public let provenance: BriefingTourProvenance
    public let overallBriefing: String
    public let stops: [BriefingTourStop]
    public let fallbackReason: String?
}

/// Single structured decoded attribute produced deterministically in Rust.
public struct BriefingDecodedField: Codable, Equatable, Hashable, Sendable {
    public let label: String
    public let value: String

    public init(label: String, value: String) {
        self.label = label
        self.value = value
    }
}

/// Briefing item enriched in Rust with spatial anchor, route projection, deterministic badges, and decoded English.
public struct BriefingProjectedItem: Codable, Equatable, Sendable {
    public let item: BriefingAttentionItem
    public let anchor: BriefingStopAnchor?
    public let phase: BriefingFlightPhase
    public let alongTrackNm: Double?
    public let crossTrackNm: Double?
    public let legBearingDeg: Double?
    public let altitudeConflict: Bool
    public let factualBadges: [String]
    public let decodedText: String
    public let decodedFields: [BriefingDecodedField]

    private enum CodingKeys: String, CodingKey {
        case item, anchor, phase, alongTrackNm, crossTrackNm, legBearingDeg, altitudeConflict, factualBadges, decodedText, decodedFields
    }

    public init(
        item: BriefingAttentionItem,
        anchor: BriefingStopAnchor?,
        phase: BriefingFlightPhase,
        alongTrackNm: Double?,
        crossTrackNm: Double?,
        legBearingDeg: Double?,
        altitudeConflict: Bool,
        factualBadges: [String],
        decodedText: String = "",
        decodedFields: [BriefingDecodedField] = []
    ) {
        self.item = item
        self.anchor = anchor
        self.phase = phase
        self.alongTrackNm = alongTrackNm
        self.crossTrackNm = crossTrackNm
        self.legBearingDeg = legBearingDeg
        self.altitudeConflict = altitudeConflict
        self.factualBadges = factualBadges
        self.decodedText = decodedText
        self.decodedFields = decodedFields
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        item = try c.decode(BriefingAttentionItem.self, forKey: .item)
        anchor = try c.decodeIfPresent(BriefingStopAnchor.self, forKey: .anchor)
        phase = try c.decode(BriefingFlightPhase.self, forKey: .phase)
        alongTrackNm = try c.decodeIfPresent(Double.self, forKey: .alongTrackNm)
        crossTrackNm = try c.decodeIfPresent(Double.self, forKey: .crossTrackNm)
        legBearingDeg = try c.decodeIfPresent(Double.self, forKey: .legBearingDeg)
        altitudeConflict = try c.decode(Bool.self, forKey: .altitudeConflict)
        factualBadges = try c.decode([String].self, forKey: .factualBadges)
        decodedText = try c.decodeIfPresent(String.self, forKey: .decodedText) ?? ""
        decodedFields = try c.decodeIfPresent([BriefingDecodedField].self, forKey: .decodedFields) ?? []
    }
}

/// Route waypoint input sent to Rust for corridor projection.
public struct BriefingRouteWaypoint: Codable, Equatable, Sendable {
    public let ident: String
    public let latitudeDeg: Double
    public let longitudeDeg: Double

    public init(ident: String, latitudeDeg: Double, longitudeDeg: Double) {
        self.ident = ident
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
    }
}

/// Short key (`B1`, `B2`, ...) to canonical `BriefingAttentionItem.id` mapping.
public struct BriefingShortKeyMapping: Codable, Equatable, Sendable {
    public let shortKey: String
    public let itemId: String

    public init(shortKey: String, itemId: String) {
        self.shortKey = shortKey
        self.itemId = itemId
    }
}

/// Per-runway-end operational availability and declared/effective distances in feet.
public struct BriefingRunwayEndAdequacy: Codable, Equatable, Sendable {
    public let runwayLabel: String
    public let end: String
    public let effectiveTakeoffFt: Int?
    public let effectiveLandingFt: Int?
    public let toraFt: Int?
    public let todaFt: Int?
    public let asdaFt: Int?
    public let ldaFt: Int?
    public let maxWingspanFt: Int?
    public let wingspanBlocked: Bool
    public let meetsTakeoff: Bool?
    public let meetsLanding: Bool?
}

/// Deterministic runway closure & remaining length adequacy check for a key airport.
public struct BriefingRunwayAdequacy: Codable, Equatable, Sendable {
    public let airport: String
    public let openRunwayCount: Int
    public let closedRunwayCount: Int
    public let longestOpenRunwayFt: Int
    public let longestTakeoffFt: Int?
    public let longestLandingFt: Int?
    public let closedRunwayLabels: [String]
    public let restrictions: [String]
    public let meetsRequiredLength: Bool?
    public let meetsTakeoffLength: Bool?
    public let meetsLandingLength: Bool?
    public let runwayEnds: [BriefingRunwayEndAdequacy]
    public let summary: String

    private enum CodingKeys: String, CodingKey {
        case airport, openRunwayCount, closedRunwayCount, longestOpenRunwayFt
        case longestTakeoffFt, longestLandingFt, closedRunwayLabels, restrictions
        case meetsRequiredLength, meetsTakeoffLength, meetsLandingLength, runwayEnds, summary
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        airport = try c.decode(String.self, forKey: .airport)
        openRunwayCount = try c.decode(Int.self, forKey: .openRunwayCount)
        closedRunwayCount = try c.decode(Int.self, forKey: .closedRunwayCount)
        longestOpenRunwayFt = try c.decode(Int.self, forKey: .longestOpenRunwayFt)
        longestTakeoffFt = try c.decodeIfPresent(Int.self, forKey: .longestTakeoffFt)
        longestLandingFt = try c.decodeIfPresent(Int.self, forKey: .longestLandingFt)
        closedRunwayLabels = try c.decode([String].self, forKey: .closedRunwayLabels)
        restrictions = try c.decodeIfPresent([String].self, forKey: .restrictions) ?? []
        meetsRequiredLength = try c.decodeIfPresent(Bool.self, forKey: .meetsRequiredLength)
        meetsTakeoffLength = try c.decodeIfPresent(Bool.self, forKey: .meetsTakeoffLength)
        meetsLandingLength = try c.decodeIfPresent(Bool.self, forKey: .meetsLandingLength)
        runwayEnds = try c.decodeIfPresent([BriefingRunwayEndAdequacy].self, forKey: .runwayEnds) ?? []
        summary = try c.decode(String.self, forKey: .summary)
    }
}

/// Model-agnostic prompt, Draft 2020-12 JSON Schema, Fact Sheet, and 0ms fallback prepared by Rust.
public struct BriefingPlanPromptBundle: Codable, Equatable, Sendable {
    public let briefingId: String
    public let systemInstructions: String
    public let userPrompt: String
    public let shortKeys: [String]
    public let keyMappings: [BriefingShortKeyMapping]
    public let jsonSchemaData: Data
    public let fallbackTour: BriefingFlightTour
    public let factSheet: String
    public let runwayAdequacy: [BriefingRunwayAdequacy]

    private enum CodingKeys: String, CodingKey {
        case briefingId, systemInstructions, userPrompt, shortKeys, keyMappings, jsonSchema, fallbackTour, factSheet, runwayAdequacy
    }

    public init(
        briefingId: String,
        systemInstructions: String,
        userPrompt: String,
        shortKeys: [String],
        keyMappings: [BriefingShortKeyMapping],
        jsonSchemaData: Data,
        fallbackTour: BriefingFlightTour,
        factSheet: String = "",
        runwayAdequacy: [BriefingRunwayAdequacy] = []
    ) {
        self.briefingId = briefingId
        self.systemInstructions = systemInstructions
        self.userPrompt = userPrompt
        self.shortKeys = shortKeys
        self.keyMappings = keyMappings
        self.jsonSchemaData = jsonSchemaData
        self.fallbackTour = fallbackTour
        self.factSheet = factSheet
        self.runwayAdequacy = runwayAdequacy
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        briefingId = try c.decode(String.self, forKey: .briefingId)
        systemInstructions = try c.decode(String.self, forKey: .systemInstructions)
        userPrompt = try c.decode(String.self, forKey: .userPrompt)
        shortKeys = try c.decode([String].self, forKey: .shortKeys)
        keyMappings = try c.decode([BriefingShortKeyMapping].self, forKey: .keyMappings)
        fallbackTour = try c.decode(BriefingFlightTour.self, forKey: .fallbackTour)
        factSheet = try c.decodeIfPresent(String.self, forKey: .factSheet) ?? ""
        runwayAdequacy = try c.decodeIfPresent([BriefingRunwayAdequacy].self, forKey: .runwayAdequacy) ?? []
        let rawJson = try c.decode(AnyCodableValue.self, forKey: .jsonSchema)
        jsonSchemaData = (try? JSONEncoder().encode(rawJson)) ?? Data("{}".utf8)
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(briefingId, forKey: .briefingId)
        try c.encode(systemInstructions, forKey: .systemInstructions)
        try c.encode(userPrompt, forKey: .userPrompt)
        try c.encode(shortKeys, forKey: .shortKeys)
        try c.encode(keyMappings, forKey: .keyMappings)
        try c.encode(fallbackTour, forKey: .fallbackTour)
        try c.encode(factSheet, forKey: .factSheet)
        try c.encode(runwayAdequacy, forKey: .runwayAdequacy)
        if let rawJson = try? JSONDecoder().decode(AnyCodableValue.self, from: jsonSchemaData) {
            try c.encode(rawJson, forKey: .jsonSchema)
        }
    }
}

/// Unvalidated tour stop draft returned by an LLM backend before Rust grounding.
public struct RawTourStopDraft: Codable, Equatable, Sendable {
    public let phase: String
    public let title: String
    public let pilotTakeaway: String
    public let itemIds: [String]
    public let cameraPreset: String

    public init(
        phase: String,
        title: String,
        pilotTakeaway: String,
        itemIds: [String],
        cameraPreset: String
    ) {
        self.phase = phase
        self.title = title
        self.pilotTakeaway = pilotTakeaway
        self.itemIds = itemIds
        self.cameraPreset = cameraPreset
    }
}

/// Unvalidated root response decoded from structured LLM output before Rust validation.
public struct RawTourDraftResponse: Codable, Equatable, Sendable {
    public let overallBriefing: String
    public let stops: [RawTourStopDraft]

    public init(overallBriefing: String, stops: [RawTourStopDraft]) {
        self.overallBriefing = overallBriefing
        self.stops = stops
    }
}

/// Tool call response returned by Rust `BriefingToolExecutor`.
public struct BriefingToolResponse: Codable, Equatable, Sendable {
    public let outputText: String
    public let focusedItemId: String?
    public let focusedPreset: BriefingCameraPreset?
}

/// Deterministic Q&A reply returned by Rust when no LLM backend is active.
public struct BriefingAssistantFallbackReply: Codable, Equatable, Sendable {
    public let text: String
    public let focusedItemId: String?
    public let referencedItemIds: [String]
}

/// Response returned by `BriefingLLMBackend.answerWithTools` or router fallback.
public struct BriefingAssistantResponse: Equatable, Sendable {
    public let answerText: String
    public let provenance: BriefingTourProvenance
    public let focusedItemId: String?
    public let focusedPreset: BriefingCameraPreset?
    public let citedItemIds: [String]

    public init(
        answerText: String,
        provenance: BriefingTourProvenance,
        focusedItemId: String? = nil,
        focusedPreset: BriefingCameraPreset? = nil,
        citedItemIds: [String] = []
    ) {
        self.answerText = answerText
        self.provenance = provenance
        self.focusedItemId = focusedItemId
        self.focusedPreset = focusedPreset
        self.citedItemIds = citedItemIds
    }
}

/// Chat message displayed in the interactive Briefing Assistant sheet.
public struct BriefingAssistantMessage: Equatable, Identifiable, Sendable {
    public enum Role: String, Equatable, Sendable {
        case pilot
        case assistant
    }

    public let id: UUID
    public let role: Role
    public let text: String
    public let provenance: BriefingTourProvenance?
    public let focusedItemId: String?
    public let citedItemIds: [String]
    public let timestamp: Date

    public init(
        id: UUID = UUID(),
        role: Role,
        text: String,
        provenance: BriefingTourProvenance? = nil,
        focusedItemId: String? = nil,
        citedItemIds: [String] = [],
        timestamp: Date = Date()
    ) {
        self.id = id
        self.role = role
        self.text = text
        self.provenance = provenance
        self.focusedItemId = focusedItemId
        self.citedItemIds = citedItemIds
        self.timestamp = timestamp
    }
}

/// Optional OpenAI-compatible remote/local endpoint configuration (cloud API, Ollama, LM Studio, MLX server).
public struct BriefingExternalLLMConfig: Codable, Equatable, Sendable {
    public var enabled: Bool
    public var baseURLString: String
    public var apiKey: String
    public var model: String

    public init(
        enabled: Bool = false,
        baseURLString: String = "",
        apiKey: String = "",
        model: String = "gpt-4o-mini"
    ) {
        self.enabled = enabled
        self.baseURLString = baseURLString
        self.apiKey = apiKey
        self.model = model
    }

    public var isConfigured: Bool {
        enabled && !baseURLString.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && !model.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }
}

/// Lightweight persisted store for `BriefingExternalLLMConfig`.
public final class BriefingExternalLLMStore: @unchecked Sendable {
    private let defaults: UserDefaults
    private let storageKey = "com.sokolysystems.flightdeck.briefing.externalLlm"

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    public func load() -> BriefingExternalLLMConfig {
        guard let data = defaults.data(forKey: storageKey),
              let decoded = try? JSONDecoder().decode(BriefingExternalLLMConfig.self, from: data) else {
            return BriefingExternalLLMConfig()
        }
        return decoded
    }

    public func save(_ config: BriefingExternalLLMConfig) {
        guard let data = try? JSONEncoder().encode(config) else { return }
        defaults.set(data, forKey: storageKey)
    }
}

/// Helper for preserving arbitrary nested JSON values (`jsonSchema`) inside Codable structs.
private enum AnyCodableValue: Codable, Equatable, Sendable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([AnyCodableValue])
    case object([String: AnyCodableValue])

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .null
        } else if let b = try? container.decode(Bool.self) {
            self = .bool(b)
        } else if let n = try? container.decode(Double.self) {
            self = .number(n)
        } else if let s = try? container.decode(String.self) {
            self = .string(s)
        } else if let a = try? container.decode([AnyCodableValue].self) {
            self = .array(a)
        } else if let o = try? container.decode([String: AnyCodableValue].self) {
            self = .object(o)
        } else {
            self = .null
        }
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .null: try container.encodeNil()
        case let .bool(b): try container.encode(b)
        case let .number(n): try container.encode(n)
        case let .string(s): try container.encode(s)
        case let .array(a): try container.encode(a)
        case let .object(o): try container.encode(o)
        }
    }
}
