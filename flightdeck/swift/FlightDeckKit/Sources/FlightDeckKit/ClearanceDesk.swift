import Foundation
import flightdeck_ffiFFI

// MARK: - Events

/// Something that happened to a flight's clearance, reported to the Rust clearance desk.
public enum ClearanceEvent: Encodable, Sendable, Equatable {
    case tick
    case availabilityChanged(departure: String, availability: ClearanceAvailability)
    case requested
    case clearanceReceived(DepartureClearance)
    case requestFailed(reason: String, retryable: Bool)
    /// `revision` is the one the pilot saw when accepting.
    case acknowledged(revision: UInt32)
    case flightPlanChanged(FlightPlanRecord)

    private enum CodingKeys: String, CodingKey {
        case event, departure, availability, clearance, reason, retryable, revision, record
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .tick:
            try c.encode("tick", forKey: .event)
        case let .availabilityChanged(departure, availability):
            try c.encode("availabilityChanged", forKey: .event)
            try c.encode(departure, forKey: .departure)
            try c.encode(availability, forKey: .availability)
        case .requested:
            try c.encode("requested", forKey: .event)
        case let .clearanceReceived(clearance):
            try c.encode("clearanceReceived", forKey: .event)
            try c.encode(clearance, forKey: .clearance)
        case let .requestFailed(reason, retryable):
            try c.encode("requestFailed", forKey: .event)
            try c.encode(reason, forKey: .reason)
            try c.encode(retryable, forKey: .retryable)
        case let .acknowledged(revision):
            try c.encode("acknowledged", forKey: .event)
            try c.encode(revision, forKey: .revision)
        case let .flightPlanChanged(record):
            try c.encode("flightPlanChanged", forKey: .event)
            try c.encode(record, forKey: .record)
        }
    }
}

// MARK: - State

/// Where the flight stands in getting its clearance. Times are UTC UNIX seconds.
public enum ClearancePhase: Decodable, Sendable, Equatable {
    public enum IneligibleReason: String, Decodable, Sendable {
        case notIfr, notFiled, missingDeparture, missingDepartureTime
    }

    public enum ExpiryReason: String, Decodable, Sendable {
        case voidTimePassed, windowClosed
    }

    case notEligible(reason: IneligibleReason)
    case availabilityUnknown
    case notOffered
    case tooEarly(opensAtUnix: Int64)
    case readyToRequest(closesAtUnix: Int64)
    case requested(requestedAtUnix: Int64)
    case received
    case superseded(previousRevision: UInt32)
    case acknowledged(acknowledgedAtUnix: Int64)
    case expired(reason: ExpiryReason, expiredAtUnix: Int64)
    case failed(reason: String, retryable: Bool)

    private enum CodingKeys: String, CodingKey {
        case kind, reason, retryable, opensAtUnix, closesAtUnix, requestedAtUnix
        case previousRevision, acknowledgedAtUnix, expiredAtUnix
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        func time(_ key: CodingKeys) throws -> Int64 { try c.decode(Int64.self, forKey: key) }
        switch try c.decode(String.self, forKey: .kind) {
        case "notEligible":
            self = .notEligible(reason: try c.decode(IneligibleReason.self, forKey: .reason))
        case "availabilityUnknown": self = .availabilityUnknown
        case "notOffered": self = .notOffered
        case "tooEarly": self = .tooEarly(opensAtUnix: try time(.opensAtUnix))
        case "readyToRequest": self = .readyToRequest(closesAtUnix: try time(.closesAtUnix))
        case "requested": self = .requested(requestedAtUnix: try time(.requestedAtUnix))
        case "received": self = .received
        case "superseded":
            self = .superseded(previousRevision: try c.decode(UInt32.self, forKey: .previousRevision))
        case "acknowledged":
            self = .acknowledged(acknowledgedAtUnix: try time(.acknowledgedAtUnix))
        case "expired":
            self = .expired(
                reason: try c.decode(ExpiryReason.self, forKey: .reason),
                expiredAtUnix: try time(.expiredAtUnix)
            )
        case "failed":
            self = .failed(
                reason: try c.decode(String.self, forKey: .reason),
                retryable: try c.decode(Bool.self, forKey: .retryable)
            )
        case let other: throw unknownKind(other, c.codingPath)
        }
    }
}

/// Part of the plan that no longer agrees with the clearance.
public enum ClearancePlanChange: String, Decodable, Sendable {
    case callsign, departure, flightRules, destination, route, cruiseAltitude, departureTime
}

/// One fix, airway, or procedure in a route comparison.
public struct ClearanceRouteElement: Decodable, Sendable, Equatable {
    public enum Change: String, Decodable, Sendable {
        case unchanged, added, removed
    }

    public var text: String
    public var change: Change
}

/// The cleared cruise altitude against the filed one.
public enum ClearanceAltitudeComparison: Decodable, Sendable, Equatable {
    case notStated
    case asFiled(altitudeFt: UInt32)
    case changed(filedFt: UInt32?, clearedFt: UInt32)

    private enum CodingKeys: String, CodingKey { case kind, altitudeFt, filedFt, clearedFt }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "notStated": self = .notStated
        case "asFiled": self = .asFiled(altitudeFt: try c.decode(UInt32.self, forKey: .altitudeFt))
        case "changed":
            self = .changed(
                filedFt: try c.decodeIfPresent(UInt32.self, forKey: .filedFt),
                clearedFt: try c.decode(UInt32.self, forKey: .clearedFt)
            )
        case let other: throw unknownKind(other, c.codingPath)
        }
    }
}

/// The clearance against the filed plan.
public struct ClearanceFiledComparison: Decodable, Sendable, Equatable {
    public var isAsFiled: Bool
    public var route: [ClearanceRouteElement]
    public var altitude: ClearanceAltitudeComparison
    /// The clearance limit, when it is not the filed destination.
    public var changedLimit: ClearanceLimit?
    /// Words of the cleared route that were not understood. The pilot has to read them.
    public var unread: [String]
}

/// The clearance against the revision it replaced.
public struct ClearanceRevisionDiff: Decodable, Sendable, Equatable {
    public struct FieldChange: Decodable, Sendable, Equatable {
        public enum Field: String, Decodable, Sendable {
            case clearanceLimit, sid, initialClimb, expectAltitude, departureFrequency, squawk
            case holdForRelease, releaseTime, voidTime, edct, remarks
        }

        public var field: Field
        public var before: String?
        public var after: String?
    }

    public var fromRevision: UInt32
    public var toRevision: UInt32
    /// True when the pilot had accepted the earlier revision.
    public var wasAcknowledged: Bool
    public var routeChanged: Bool
    public var route: [ClearanceRouteElement]
    public var changes: [FieldChange]
}

/// Request window, limits included. Times are UTC UNIX seconds.
public struct ClearanceRequestWindow: Decodable, Sendable, Equatable {
    public var opensAtUnix: Int64
    public var closesAtUnix: Int64
}

/// How to get the clearance by voice. `instruction` is never empty.
public struct ClearanceVoiceAlternative: Decodable, Sendable, Equatable {
    public var instruction: String
    public var frequencyKhz: UInt32?
    public var phone: String?
}

/// Why the desk refused the last event.
public struct ClearanceRejection: Decodable, Sendable, Equatable {
    public var code: String
    public var message: String
}

/// Everything the clearance screen shows, computed in Rust. Changes only through
/// `FlightDeckController.clearanceDesk(_:applying:)`.
public struct ClearanceDeskState: Sendable, Equatable {
    private struct View: Decodable, Sendable, Equatable {
        var phase: ClearancePhase
        var headline: String
        var detail: String?
        var clearance: DepartureClearance?
        var isSimulated: Bool
        var planChanges: [ClearancePlanChange]
        var planChangeWarning: String?
        var filedComparison: ClearanceFiledComparison?
        var revisionDiff: ClearanceRevisionDiff?
        var window: ClearanceRequestWindow?
        var voice: ClearanceVoiceAlternative
        var request: ActionCapability
        var acknowledge: ActionCapability
        var loadStandby: ActionCapability
        var rejection: ClearanceRejection?
    }

    private let view: View
    /// The state exactly as Rust returned it. Rust gets the same bytes back, so nothing this
    /// version of the app does not decode can be lost on the way. Save this to keep the state.
    public let json: Data

    public var phase: ClearancePhase { view.phase }
    public var headline: String { view.headline }
    public var detail: String? { view.detail }
    /// The newest accepted clearance, in every phase once there is one.
    public var clearance: DepartureClearance? { view.clearance }
    /// True when `clearance` was not issued by ATC. Say so wherever it is shown.
    public var isSimulated: Bool { view.isSimulated }
    public var planChanges: [ClearancePlanChange] { view.planChanges }
    public var planChangeWarning: String? { view.planChangeWarning }
    public var filedComparison: ClearanceFiledComparison? { view.filedComparison }
    public var revisionDiff: ClearanceRevisionDiff? { view.revisionDiff }
    public var window: ClearanceRequestWindow? { view.window }
    public var voice: ClearanceVoiceAlternative { view.voice }
    public var request: ActionCapability { view.request }
    public var acknowledge: ActionCapability { view.acknowledge }
    public var loadStandby: ActionCapability { view.loadStandby }
    public var rejection: ClearanceRejection? { view.rejection }

    /// Restores a state from its saved `json`.
    public init(json: Data) throws {
        do {
            view = try JSONDecoder().decode(View.self, from: json)
        } catch {
            throw FplBridgeError.decoding("Failed to decode the clearance state: \(error)")
        }
        self.json = json
    }

    /// Opens the clearance desk of a flight plan. Open a new one after refiling, because the
    /// revision numbers start again.
    public init(
        opening record: FlightPlanRecord,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws {
        let recordJson = try jsonString(record)
        try self.init(json: try reply {
            recordJson.withCString { flightdeck_fpl_clearance_desk_open_json($0, nowUnix) }
        })
    }

    /// The state after `event`. An event the desk refuses leaves the clearance as it was and sets
    /// `rejection`; this throws only when the call itself fails. The points of `session` tell a
    /// cleared route from plain language, and `airways` lets it join the filed one along an airway.
    func applying(
        _ event: ClearanceEvent,
        session: OpaquePointer?,
        airways: CifpProcedureDatabase?,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> ClearanceDeskState {
        let stateJson = String(decoding: json, as: UTF8.self)
        let eventJson = try jsonString(event)
        // Keeps the database open during the call.
        let reduced = try withExtendedLifetime(airways) {
            try reply {
                stateJson.withCString { state in
                    eventJson.withCString { event in
                        flightdeck_fpl_clearance_desk_reduce_json(
                            session, airways?.handle?.raw, state, event, nowUnix
                        )
                    }
                }
            }
        }
        return try ClearanceDeskState(json: reduced)
    }

    /// Returns `record` with the accepted clearance staged in its standby slot. The active plan is
    /// unchanged; the pilot swaps the standby plan in.
    public func loadingIntoStandby(
        of record: FlightPlanRecord,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanRecord {
        let stateJson = String(decoding: json, as: UTF8.self)
        let recordJson = try jsonString(record)
        let data = try reply {
            stateJson.withCString { state in
                recordJson.withCString { record in
                    flightdeck_fpl_clearance_load_standby_json(state, record, nowUnix)
                }
            }
        }
        do {
            return try JSONDecoder().decode(FlightPlanRecord.self, from: data)
        } catch {
            throw FplBridgeError.decoding("Failed to decode the loaded flight plan: \(error)")
        }
    }
}

// MARK: - FFI

private struct RustErrorEnvelope: Decodable {
    struct Body: Decodable {
        var code: String
        var message: String
    }

    var error: Body
}

private func jsonString(_ value: some Encodable) throws -> String {
    String(decoding: try JSONEncoder().encode(value), as: UTF8.self)
}

private func reply(_ call: () -> FlightDeckByteBuffer) throws -> Data {
    let buffer = call()
    defer { flightdeck_byte_buffer_free(buffer) }
    guard let bytes = buffer.ptr, buffer.len > 0 else {
        throw FplBridgeError.decoding("Empty FFI byte buffer.")
    }
    let data = Data(bytes: bytes, count: buffer.len)
    if let refused = try? JSONDecoder().decode(RustErrorEnvelope.self, from: data) {
        throw FplBridgeError.rust(code: refused.error.code, message: refused.error.message)
    }
    return data
}
