import Foundation

// MARK: - Clearance

/// How far a clearance reaches. Only an airport can become the plan's destination.
public enum ClearanceLimit: Codable, Sendable, Equatable {
    case airport(ident: String)
    case fix(ident: String)

    public var ident: String {
        switch self {
        case let .airport(ident), let .fix(ident): return ident
        }
    }

    private enum CodingKeys: String, CodingKey { case kind, ident }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let ident = try c.decode(String.self, forKey: .ident)
        switch try c.decode(String.self, forKey: .kind) {
        case "airport": self = .airport(ident: ident)
        case "fix": self = .fix(ident: ident)
        case let other: throw unknownKind(other, c.codingPath)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .airport: try c.encode("airport", forKey: .kind)
        case .fix: try c.encode("fix", forKey: .kind)
        }
        try c.encode(ident, forKey: .ident)
    }
}

/// Route granted by a clearance.
public enum ClearedRoute: Codable, Sendable, Equatable {
    case asFiled
    case fullRoute(routeText: String)

    private enum CodingKeys: String, CodingKey { case kind, routeText }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "asFiled": self = .asFiled
        case "fullRoute": self = .fullRoute(routeText: try c.decode(String.self, forKey: .routeText))
        case let other: throw unknownKind(other, c.codingPath)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .asFiled:
            try c.encode("asFiled", forKey: .kind)
        case let .fullRoute(routeText):
            try c.encode("fullRoute", forKey: .kind)
            try c.encode(routeText, forKey: .routeText)
        }
    }
}

/// First altitude instruction.
public enum InitialClimb: Codable, Sendable, Equatable {
    case maintain(altitudeFt: UInt32)
    case climbViaSid(topAltitudeFt: UInt32?)

    private enum CodingKeys: String, CodingKey { case kind, altitudeFt, topAltitudeFt }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "maintain":
            self = .maintain(altitudeFt: try c.decode(UInt32.self, forKey: .altitudeFt))
        case "climbViaSid":
            self = .climbViaSid(topAltitudeFt: try c.decodeIfPresent(UInt32.self, forKey: .topAltitudeFt))
        case let other: throw unknownKind(other, c.codingPath)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .maintain(altitudeFt):
            try c.encode("maintain", forKey: .kind)
            try c.encode(altitudeFt, forKey: .altitudeFt)
        case let .climbViaSid(topAltitudeFt):
            try c.encode("climbViaSid", forKey: .kind)
            try c.encodeIfPresent(topAltitudeFt, forKey: .topAltitudeFt)
        }
    }
}

/// Assigned standard instrument departure.
public struct SidAssignment: Codable, Sendable, Equatable {
    public var name: String
    public var transition: String?

    public init(name: String, transition: String? = nil) {
        self.name = name
        self.transition = transition
    }
}

/// "Expect … N minutes after departure".
public struct ExpectAltitude: Codable, Sendable, Equatable {
    public var altitudeFt: UInt32
    public var minutesAfterDeparture: UInt16

    public init(altitudeFt: UInt32, minutesAfterDeparture: UInt16) {
        self.altitudeFt = altitudeFt
        self.minutesAfterDeparture = minutesAfterDeparture
    }
}

/// Limits on when the aircraft may take off. Times are UTC UNIX seconds.
public struct ReleaseRestrictions: Codable, Sendable, Equatable {
    public var holdForRelease: Bool
    public var releaseTimeUnix: Int64?
    public var voidTimeUnix: Int64?
    public var edctUnix: Int64?

    public init(
        holdForRelease: Bool = false,
        releaseTimeUnix: Int64? = nil,
        voidTimeUnix: Int64? = nil,
        edctUnix: Int64? = nil
    ) {
        self.holdForRelease = holdForRelease
        self.releaseTimeUnix = releaseTimeUnix
        self.voidTimeUnix = voidTimeUnix
        self.edctUnix = edctUnix
    }
}

/// One revision of an IFR departure clearance. Rust refuses a squawk or frequency that cannot be
/// real when the clearance enters the desk.
public struct DepartureClearance: Codable, Sendable, Equatable {
    public var callsign: String
    public var departure: String
    public var clearanceLimit: ClearanceLimit
    public var route: ClearedRoute
    public var sid: SidAssignment?
    public var initialClimb: InitialClimb
    public var expectAltitude: ExpectAltitude?
    public var departureFrequencyKhz: UInt32?
    public var squawk: String
    public var release: ReleaseRestrictions
    public var issuingFacility: String
    public var issuedAtUnix: Int64
    /// A higher number replaces a lower one.
    public var revision: UInt32
    public var remarks: String?
    /// Message text exactly as the source delivered it.
    public var rawText: String
    /// True when no ATC facility issued this clearance. No default: every provider must say.
    public var isSimulated: Bool

    public init(
        callsign: String,
        departure: String,
        clearanceLimit: ClearanceLimit,
        route: ClearedRoute,
        sid: SidAssignment? = nil,
        initialClimb: InitialClimb,
        expectAltitude: ExpectAltitude? = nil,
        departureFrequencyKhz: UInt32? = nil,
        squawk: String,
        release: ReleaseRestrictions = ReleaseRestrictions(),
        issuingFacility: String,
        issuedAtUnix: Int64,
        revision: UInt32,
        remarks: String? = nil,
        rawText: String,
        isSimulated: Bool
    ) {
        self.callsign = callsign
        self.departure = departure
        self.clearanceLimit = clearanceLimit
        self.route = route
        self.sid = sid
        self.initialClimb = initialClimb
        self.expectAltitude = expectAltitude
        self.departureFrequencyKhz = departureFrequencyKhz
        self.squawk = squawk
        self.release = release
        self.issuingFacility = issuingFacility
        self.issuedAtUnix = issuedAtUnix
        self.revision = revision
        self.remarks = remarks
        self.rawText = rawText
        self.isSimulated = isSimulated
    }
}

// MARK: - Availability

/// Where a pilot can obtain the clearance by voice.
public struct ClearanceVoiceContact: Codable, Sendable, Equatable {
    public var facility: String?
    public var frequencyKhz: UInt32?
    public var phone: String?

    public init(facility: String? = nil, frequencyKhz: UInt32? = nil, phone: String? = nil) {
        self.facility = facility
        self.frequencyKhz = frequencyKhz
        self.phone = phone
    }
}

/// Data-link clearance service at one airport.
public enum ClearanceAvailability: Encodable, Sendable, Equatable {
    case unknown(voice: ClearanceVoiceContact?)
    case notOffered(voice: ClearanceVoiceContact?)
    case offered(voice: ClearanceVoiceContact?)

    private enum CodingKeys: String, CodingKey { case kind, voice }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .unknown(voice):
            try c.encode("unknown", forKey: .kind)
            try c.encodeIfPresent(voice, forKey: .voice)
        case let .notOffered(voice):
            try c.encode("notOffered", forKey: .kind)
            try c.encodeIfPresent(voice, forKey: .voice)
        case let .offered(voice):
            try c.encode("offered", forKey: .kind)
            try c.encodeIfPresent(voice, forKey: .voice)
        }
    }
}

// MARK: - Provider

/// Why a provider could not deliver or acknowledge a clearance.
public struct ClearanceDeliveryError: Error, LocalizedError, Sendable, Equatable {
    /// Reason in words the pilot can act on.
    public var reason: String
    /// True when asking again may succeed.
    public var isRetryable: Bool

    public init(reason: String, isRetryable: Bool) {
        self.reason = reason
        self.isRetryable = isRetryable
    }

    public var errorDescription: String? { reason }
}

/// Source of data-link departure clearances. Implementations translate a service's own format into
/// `DepartureClearance`; every rule about using one stays in the Rust clearance desk.
///
/// Each method must finish, by timeout if need be. The caller reports the outcome to the desk as a
/// `ClearanceEvent`.
public protocol ClearanceDeliveryProvider: Sendable {
    /// Whether `departure` offers clearances by data, with the voice contact if known.
    func availability(departure: String) async throws -> ClearanceAvailability

    /// Asks for the clearance of `record` and waits for the answer. Throws
    /// `ClearanceDeliveryError` when none is coming.
    func requestClearance(for record: FlightPlanRecord) async throws -> DepartureClearance

    /// Tells ATC that the pilot accepts `clearance`. Report `.acknowledged` to the desk only after
    /// this returns: until then ATC does not know.
    func acknowledge(_ clearance: DepartureClearance) async throws

    /// Revisions ATC issues without being asked. Finishes when no more can come.
    func revisions(for record: FlightPlanRecord) -> AsyncStream<DepartureClearance>
}

/// Provider for builds without a clearance service: no airport offers clearances by data.
public struct UnavailableClearanceProvider: ClearanceDeliveryProvider {
    public init() {}

    public func availability(departure _: String) async throws -> ClearanceAvailability {
        .notOffered(voice: nil)
    }

    public func requestClearance(for _: FlightPlanRecord) async throws -> DepartureClearance {
        throw Self.notOffered
    }

    public func acknowledge(_: DepartureClearance) async throws {
        throw Self.notOffered
    }

    public func revisions(for _: FlightPlanRecord) -> AsyncStream<DepartureClearance> {
        AsyncStream { $0.finish() }
    }

    private static let notOffered = ClearanceDeliveryError(
        reason: "Clearances by data are not available. Contact ATC by voice.",
        isRetryable: false
    )
}

func unknownKind(_ kind: String, _ path: [any CodingKey]) -> DecodingError {
    .dataCorrupted(.init(codingPath: path, debugDescription: "Unknown clearance kind '\(kind)'."))
}
