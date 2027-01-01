import Foundation
import flightdeck_ffiFFI

/// One complete decision from the same frame as the HUD tape.
public struct HudAltimetry: Decodable, Equatable, Sendable {
    /// The reference attached to the current value.
    public enum Reference: String, Decodable, Sendable {
        case baro = "BARO"
        case msl = "MSL"
        case standard = "STD"
    }

    /// Advisories enabled for the pilot. Cabin findings are separate.
    public enum Notice: String, Decodable, Sendable {
        case check = "Check altimeter setting"
        case lost = "Baro lost, showing GPS"
        case missing = "Baro lost"
    }

    /// The same reference in the two dial units.
    public struct Setting: Decodable, Equatable, Sendable {
        public let inHg: Double
        public let hpa: Double
        public let standard: Bool
    }

    /// A geographically and temporally qualified observation.
    public struct Station: Decodable, Equatable, Sendable {
        public let id: String
        public let inHg: Double
        public let hpa: Double
        public let observed: Int64
        public let distanceNm: Double
    }

    /// Surveyed field under the aircraft on the ground.
    public struct Field: Decodable, Equatable, Sendable {
        public let id: String
        public let elevationFt: Double
        public let hpa: Double
        public let inHg: Double
    }

    public let reference: Reference
    public let feet: Double?
    public let setting: Setting?
    public let gpsFt: Double?
    public let station: Station?
    public let offer: Station?
    public let offerStd: Bool
    public let field: Field?
    public let notice: Notice?
    public let dial: Setting
    public let previewFt: Double?

    private enum CodingKeys: String, CodingKey {
        case reference = "class"
        case feet, setting, gpsFt, station, offer, offerStd, field, notice, dial, previewFt
    }

    static func decode(_ data: Data) -> Self? {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try? decoder.decode(Self.self, from: data)
    }
}

/// Diagnostic observations. Never used as a source or as a pilot alert.
public struct CabinDetails: Decodable, Equatable, Sendable {
    public enum Behaviour: String, Decodable, Sendable {
        case unknown = "Unknown"
        case outside = "Outside"
        case pressurized = "Pressurized"
    }

    public enum Finding: String, Decodable, Sendable {
        case clear = "Clear"
        case vent = "Vent"
        case staticBlocked = "StaticBlocked"
        case cabinLeak = "CabinLeak"
        case oldSetting = "OldSetting"
    }

    public let behaviour: Behaviour
    public let finding: Finding?
    public let deltaFt: Double?
    public let differentialPsi: Double?

    private enum CodingKeys: String, CodingKey {
        case behaviour, finding
        case deltaFt = "delta_ft"
        case differentialPsi = "differential_psi"
    }
}

/// The dial sends only the pilot's input. Rust owns both detent arithmetic and limits.
public enum AltimeterAction: UInt8, Sendable {
    case inches = 1
    case hectopascals = 2
    case standard = 3
    case stepInches = 4
    case stepHpa = 5
    case useGps = 6
}

/// Read inside the frame lock and publish outside it. Unchanged frames allocate nothing.
struct AltimetryUpdate {
    let revision: UInt64
    let tape: HudAltimetry?

    init?(_ session: OpaquePointer, previous: UInt64?) {
        let revision = flightdeck_session_altimetry_revision(session)
        guard previous != revision else { return nil }
        self.revision = revision
        let buffer = flightdeck_session_altimetry_json(session)
        defer { flightdeck_byte_buffer_free(buffer) }
        if let bytes = buffer.ptr, buffer.len > 0 {
            tape = HudAltimetry.decode(Data(bytes: bytes, count: buffer.len))
        } else {
            tape = nil
        }
    }
}

extension FlightDeckController {
    /// Apply a local dial event and render the resulting selection immediately.
    @discardableResult
    public func dialAltimeter(_ action: AltimeterAction, value: Int32 = 0, nowMs: UInt64? = nil) -> Bool {
        guard sessionHandle.withSession({ flightdeck_session_dial_altimeter($0, action.rawValue, value) }) == true
        else { return false }
        guard stepPadFrame(nowMs: nowMs, forcePublishUi: true) != nil else { return false }
        refreshPanelAndSurveillanceStatus(includeDiscovery: false)
        return true
    }
}

extension PanelAndSurveillanceStatus {
    mutating func readAltimetry(_ fields: [String: Any]) {
        altimetry = nil
        cabin = nil
        if let object = fields["altimetry"] as? [String: Any],
           let bytes = try? JSONSerialization.data(withJSONObject: object) {
            altimetry = HudAltimetry.decode(bytes)
        }
        if let object = fields["cabin"] as? [String: Any],
           let bytes = try? JSONSerialization.data(withJSONObject: object) {
            cabin = try? JSONDecoder().decode(CabinDetails.self, from: bytes)
        }
    }
}

extension ConnextRecordingState {
    mutating func observeAltimetry(_ tape: HudAltimetry?, cabin: CabinDetails?) {
        baro_setting_hpa = tape?.setting?.hpa
        baro_standard = tape?.setting?.standard
        cabin_behaviour = cabin?.behaviour.rawValue
        cabin_finding = cabin?.finding?.rawValue
    }
}
