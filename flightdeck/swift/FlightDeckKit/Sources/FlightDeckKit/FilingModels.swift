import Foundation

// MARK: - Core Identity & Authentication Gate (H-01, H-03)

/// Pilot-in-Command contact information transmitted in `pilotData` and Item 19 PIC.
public struct PilotContact: Codable, Sendable, Equatable {
    public var fullName: String
    public var phone: String
    public var homeBase: String
    public var homeBasePhone: String?

    public init(
        fullName: String = "",
        phone: String = "",
        homeBase: String = "",
        homeBasePhone: String? = nil
    ) {
        self.fullName = fullName
        self.phone = phone
        self.homeBase = homeBase
        self.homeBasePhone = homeBasePhone
    }

    enum CodingKeys: String, CodingKey {
        case fullName = "full_name"
        case phone
        case homeBase = "home_base"
        case homeBasePhone = "home_base_phone"
    }
}

/// User-bound pilot profile persisted per account in Rust `JsonDirStore`.
public struct PilotProfile: Codable, Sendable, Equatable {
    public var userId: String
    public var contact: PilotContact
    public var providerAccounts: [String: String]
    public var preferredTzOffsetMinutes: Int32
    public var preferredTzLabel: String

    public init(
        userId: String,
        contact: PilotContact = PilotContact(),
        providerAccounts: [String: String] = [:],
        preferredTzOffsetMinutes: Int32 = 0,
        preferredTzLabel: String = "UTC"
    ) {
        self.userId = userId
        self.contact = contact
        self.providerAccounts = providerAccounts
        self.preferredTzOffsetMinutes = preferredTzOffsetMinutes
        self.preferredTzLabel = preferredTzLabel
    }

    enum CodingKeys: String, CodingKey {
        case userId = "user_id"
        case contact
        case providerAccounts = "provider_accounts"
        case preferredTzOffsetMinutes = "preferred_tz_offset_minutes"
        case preferredTzLabel = "preferred_tz_label"
    }
}

/// Authentication state enforced locally before briefings or flight-plan filings (audit H-03).
public enum AuthSessionGate: Codable, Sendable, Equatable {
    case signedOut
    case authenticated(userId: String, expiresAtUnix: Int64?)

    private enum CodingKeys: String, CodingKey {
        case state
        case userId = "user_id"
        case expiresAtUnix = "expires_at_unix"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let state = try c.decode(String.self, forKey: .state)
        switch state {
        case "authenticated":
            let uid = try c.decode(String.self, forKey: .userId)
            let exp = try c.decodeIfPresent(Int64.self, forKey: .expiresAtUnix)
            self = .authenticated(userId: uid, expiresAtUnix: exp)
        default:
            self = .signedOut
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .signedOut:
            try c.encode("signed_out", forKey: .state)
        case let .authenticated(userId, expiresAtUnix):
            try c.encode("authenticated", forKey: .state)
            try c.encode(userId, forKey: .userId)
            try c.encode(expiresAtUnix, forKey: .expiresAtUnix)
        }
    }
}

// MARK: - Validation Diagnostics

public enum ValidationSeverity: String, Codable, Sendable, Equatable {
    case info
    case warning
    case error
}

public enum ValidationField: String, Codable, Sendable, Equatable {
    case aircraftId = "aircraft_id"
    case flightRules = "flight_rules"
    case flightType = "flight_type"
    case aircraftCount = "aircraft_count"
    case aircraftType = "aircraft_type"
    case wakeTurbulence = "wake_turbulence"
    case equipment10a
    case surveillance10b
    case departure
    case departureTime = "departure_time"
    case cruisingSpeed = "cruising_speed"
    case cruisingLevel = "cruising_level"
    case route
    case destination
    case totalEet = "total_eet"
    case alternate1
    case alternate2
    /// Item 18 as a whole, such as its total length.
    case field18
    case field18Sts = "field18_sts"
    case field18Pbn = "field18_pbn"
    case field18Nav = "field18_nav"
    case field18Com = "field18_com"
    case field18Dat = "field18_dat"
    case field18Sur = "field18_sur"
    case field18Dep = "field18_dep"
    case field18Dest = "field18_dest"
    case field18Dof = "field18_dof"
    case field18Reg = "field18_reg"
    case field18Eet = "field18_eet"
    case field18Sel = "field18_sel"
    case field18Typ = "field18_typ"
    case field18Code = "field18_code"
    case field18Dle = "field18_dle"
    case field18Opr = "field18_opr"
    case field18Orgn = "field18_orgn"
    case field18Per = "field18_per"
    case field18Altn = "field18_altn"
    case field18Ralt = "field18_ralt"
    case field18Talt = "field18_talt"
    case field18Rif = "field18_rif"
    case field18Rmk = "field18_rmk"
    case fuelEndurance = "fuel_endurance"
    case personsOnBoard = "persons_on_board"
    case aircraftColor = "aircraft_color"
    case supplementalRemarks = "supplemental_remarks"
    case survivalEquipment = "survival_equipment"
    case pilotData = "pilot_data"
    case pilotName = "pilot_name"
    case pilotPhone = "pilot_phone"
    case pilotHomeBase = "pilot_home_base"
    case arrivalLocation = "arrival_location"
    case authentication
}

public struct ValidationIssue: Codable, Sendable, Equatable, Identifiable {
    public var field: ValidationField
    public var severity: ValidationSeverity
    public var code: String
    public var message: String

    public var id: String { "\(field.rawValue):\(code)" }

    public init(field: ValidationField, severity: ValidationSeverity, code: String, message: String) {
        self.field = field
        self.severity = severity
        self.code = code
        self.message = message
    }
}

// MARK: - Vehicle Profile, Equipment, Performance & SAR (A-02, A-03, A-06, B-03, D-03, H-04)

public struct EquipmentToggle<Code: Codable & Sendable & Equatable & Hashable>: Codable, Sendable, Equatable, Hashable {
    public var code: Code
    public var serviceable: Bool

    public init(code: Code, serviceable: Bool = true) {
        self.code = code
        self.serviceable = serviceable
    }
}

public enum ComNavCode: String, Codable, Sendable, Equatable, Hashable, CaseIterable {
    case N, S, A, B, C, D, E1, E2, E3, F, G, H, I
    case J1, J2, J3, J4, J5, J6, J7, K, L, M1, M2, M3, O, P1, P2, P3, R, T, U, V, W, X, Y, Z
}

public struct ComNavEquipment: Codable, Sendable, Equatable {
    public var entries: [EquipmentToggle<ComNavCode>]

    public init(entries: [EquipmentToggle<ComNavCode>] = [
        EquipmentToggle(code: .S, serviceable: true),
        EquipmentToggle(code: .G, serviceable: true),
    ]) {
        self.entries = entries
    }
}

public enum TransponderCode: String, Codable, Sendable, Equatable, Hashable, CaseIterable {
    case A, C, E, H, I, L, P, S, X
}

public enum Adsb1090Code: String, Codable, Sendable, Equatable, Hashable, CaseIterable {
    case B1, B2
}

public enum AdsbUatCode: String, Codable, Sendable, Equatable, Hashable, CaseIterable {
    case U1, U2
}

public enum AdsbVdl4Code: String, Codable, Sendable, Equatable, Hashable, CaseIterable {
    case V1, V2
}

public struct SurveillanceEquipment: Codable, Sendable, Equatable {
    public var transponder: EquipmentToggle<TransponderCode>?
    public var adsb1090: EquipmentToggle<Adsb1090Code>?
    public var adsbUat: EquipmentToggle<AdsbUatCode>?
    public var adsbVdl4: EquipmentToggle<AdsbVdl4Code>?
    public var adscFansD1: Bool?
    public var adscAtnG1: Bool?

    public init(
        transponder: EquipmentToggle<TransponderCode>? = EquipmentToggle(code: .C, serviceable: true),
        adsb1090: EquipmentToggle<Adsb1090Code>? = nil,
        adsbUat: EquipmentToggle<AdsbUatCode>? = nil,
        adsbVdl4: EquipmentToggle<AdsbVdl4Code>? = nil,
        adscFansD1: Bool? = nil,
        adscAtnG1: Bool? = nil
    ) {
        self.transponder = transponder
        self.adsb1090 = adsb1090
        self.adsbUat = adsbUat
        self.adsbVdl4 = adsbVdl4
        self.adscFansD1 = adscFansD1
        self.adscAtnG1 = adscAtnG1
    }

    enum CodingKeys: String, CodingKey {
        case transponder
        case adsb1090 = "adsb_1090"
        case adsbUat = "adsb_uat"
        case adsbVdl4 = "adsb_vdl4"
        case adscFansD1 = "adsc_fans_d1"
        case adscAtnG1 = "adsc_atn_g1"
    }
}

public struct AvionicsEquipment: Codable, Sendable, Equatable {
    public var comNav: ComNavEquipment
    public var surveillance: SurveillanceEquipment

    public init(comNav: ComNavEquipment = ComNavEquipment(), surveillance: SurveillanceEquipment = SurveillanceEquipment()) {
        self.comNav = comNav
        self.surveillance = surveillance
    }

    enum CodingKeys: String, CodingKey {
        case comNav = "com_nav"
        case surveillance
    }
}

public enum WakeTurbulenceCategory: String, Codable, Sendable, Equatable, CaseIterable {
    case light = "L"
    case medium = "M"
    case heavy = "H"
}

public enum AircraftTypeDesignator: Codable, Sendable, Equatable {
    case icao(String)
    case zzzz(description: String)

    private struct ZzzzValue: Codable {
        var description: String
    }

    private enum CodingKeys: String, CodingKey {
        case kind
        case value
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let kind = try c.decode(String.self, forKey: .kind)
        switch kind {
        case "zzzz":
            let v = try c.decode(ZzzzValue.self, forKey: .value)
            self = .zzzz(description: v.description)
        default:
            let v = try c.decode(String.self, forKey: .value)
            self = .icao(v)
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .icao(code):
            try c.encode("icao", forKey: .kind)
            try c.encode(code, forKey: .value)
        case let .zzzz(description):
            try c.encode("zzzz", forKey: .kind)
            try c.encode(ZzzzValue(description: description), forKey: .value)
        }
    }

    public var displayCode: String {
        switch self {
        case let .icao(c): return c
        case .zzzz: return "ZZZZ"
        }
    }

    public var typDescription: String? {
        switch self {
        case .icao: return nil
        case let .zzzz(d): return d
        }
    }
}

public struct VehicleIdentity: Codable, Sendable, Equatable {
    public var registration: String
    public var defaultCallsign: String?
    public var aircraftType: AircraftTypeDesignator
    public var wakeTurbulence: WakeTurbulenceCategory
    public var icao24Hex: String?
    public var homeBase: String?

    public init(
        registration: String,
        defaultCallsign: String? = nil,
        aircraftType: AircraftTypeDesignator = .icao("C172"),
        wakeTurbulence: WakeTurbulenceCategory = .light,
        icao24Hex: String? = nil,
        homeBase: String? = nil
    ) {
        self.registration = registration
        self.defaultCallsign = defaultCallsign
        self.aircraftType = aircraftType
        self.wakeTurbulence = wakeTurbulence
        self.icao24Hex = icao24Hex
        self.homeBase = homeBase
    }

    enum CodingKeys: String, CodingKey {
        case registration
        case defaultCallsign = "default_callsign"
        case aircraftType = "aircraft_type"
        case wakeTurbulence = "wake_turbulence"
        case icao24Hex = "icao24_hex"
        case homeBase = "home_base"
    }
}

public struct Field18Defaults: Codable, Sendable, Equatable {
    public var pbn: [String]
    public var nav: String?
    public var com: String?
    public var dat: String?
    public var sur: String?
    public var sel: String?
    public var opr: String?
    public var orgn: String?
    public var per: String?

    public init(
        pbn: [String] = [],
        nav: String? = nil,
        com: String? = nil,
        dat: String? = nil,
        sur: String? = nil,
        sel: String? = nil,
        opr: String? = nil,
        orgn: String? = nil,
        per: String? = nil
    ) {
        self.pbn = pbn
        self.nav = nav
        self.com = com
        self.dat = dat
        self.sur = sur
        self.sel = sel
        self.opr = opr
        self.orgn = orgn
        self.per = per
    }
}

public struct EmergencyRadios: Codable, Sendable, Equatable {
    public var vhf: Bool
    public var uhf: Bool
    public var elba: Bool

    public init(vhf: Bool = false, uhf: Bool = false, elba: Bool = false) {
        self.vhf = vhf
        self.uhf = uhf
        self.elba = elba
    }
}

public struct SurvivalEquipment: Codable, Sendable, Equatable {
    public var polar: Bool
    public var desert: Bool
    public var maritime: Bool
    public var jungle: Bool

    public init(polar: Bool = false, desert: Bool = false, maritime: Bool = false, jungle: Bool = false) {
        self.polar = polar
        self.desert = desert
        self.maritime = maritime
        self.jungle = jungle
    }
}

public struct LifeJackets: Codable, Sendable, Equatable {
    public var light: Bool
    public var fluorescent: Bool
    public var uhf: Bool
    public var vhf: Bool

    public init(light: Bool = false, fluorescent: Bool = false, uhf: Bool = false, vhf: Bool = false) {
        self.light = light
        self.fluorescent = fluorescent
        self.uhf = uhf
        self.vhf = vhf
    }
}

public struct Dinghies: Codable, Sendable, Equatable {
    public var count: UInt8
    public var capacity: UInt16
    public var covered: Bool
    public var color: String

    public init(count: UInt8 = 1, capacity: UInt16 = 4, covered: Bool = true, color: String = "ORANGE") {
        self.count = count
        self.capacity = capacity
        self.covered = covered
        self.color = color
    }
}

public struct SurvivalAndAppearance: Codable, Sendable, Equatable {
    public var colorAndMarkings: String
    public var emergencyRadios: EmergencyRadios
    public var survivalEquipment: SurvivalEquipment
    public var jackets: LifeJackets
    public var dinghies: Dinghies?

    public init(
        colorAndMarkings: String = "",
        emergencyRadios: EmergencyRadios = EmergencyRadios(),
        survivalEquipment: SurvivalEquipment = SurvivalEquipment(),
        jackets: LifeJackets = LifeJackets(),
        dinghies: Dinghies? = nil
    ) {
        self.colorAndMarkings = colorAndMarkings
        self.emergencyRadios = emergencyRadios
        self.survivalEquipment = survivalEquipment
        self.jackets = jackets
        self.dinghies = dinghies
    }

    enum CodingKeys: String, CodingKey {
        case colorAndMarkings = "color_and_markings"
        case emergencyRadios = "emergency_radios"
        case survivalEquipment = "survival_equipment"
        case jackets
        case dinghies
    }
}

public enum FlightRules: String, Codable, Sendable, Equatable, CaseIterable {
    case vfr = "VFR"
    case ifr = "IFR"
}

public enum FlightType: String, Codable, Sendable, Equatable, CaseIterable {
    case S, N, G, M, D, X
}

public enum CruisingSpeed: Codable, Sendable, Equatable {
    case knots(UInt16)
    case kilometersPerHour(UInt16)
    case mach(UInt16)

    private enum CodingKeys: String, CodingKey { case kind, value }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "kilometers_per_hour": self = .kilometersPerHour(try c.decode(UInt16.self, forKey: .value))
        case "mach": self = .mach(try c.decode(UInt16.self, forKey: .value))
        default: self = .knots(try c.decode(UInt16.self, forKey: .value))
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .knots(v):
            try c.encode("knots", forKey: .kind)
            try c.encode(v, forKey: .value)
        case let .kilometersPerHour(v):
            try c.encode("kilometers_per_hour", forKey: .kind)
            try c.encode(v, forKey: .value)
        case let .mach(v):
            try c.encode("mach", forKey: .kind)
            try c.encode(v, forKey: .value)
        }
    }

    public var icaoString: String {
        switch self {
        case let .knots(v): return String(format: "N%04d", v)
        case let .kilometersPerHour(v): return String(format: "K%04d", v)
        case let .mach(v): return String(format: "M%03d", v)
        }
    }
}

public enum CruisingLevel: Codable, Sendable, Equatable {
    case altitudeHundredsFt(UInt16)
    case flightLevel(UInt16)
    case metricTens(UInt16)
    case standardMetricTens(UInt16)
    case vfr
    case vfrAltitudeHundredsFt(UInt16)

    private enum CodingKeys: String, CodingKey { case kind, value }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "flight_level": self = .flightLevel(try c.decode(UInt16.self, forKey: .value))
        case "metric_tens": self = .metricTens(try c.decode(UInt16.self, forKey: .value))
        case "standard_metric_tens": self = .standardMetricTens(try c.decode(UInt16.self, forKey: .value))
        case "vfr": self = .vfr
        case "vfr_altitude_hundreds_ft": self = .vfrAltitudeHundredsFt(try c.decode(UInt16.self, forKey: .value))
        default: self = .altitudeHundredsFt(try c.decode(UInt16.self, forKey: .value))
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .altitudeHundredsFt(v):
            try c.encode("altitude_hundreds_ft", forKey: .kind)
            try c.encode(v, forKey: .value)
        case let .flightLevel(v):
            try c.encode("flight_level", forKey: .kind)
            try c.encode(v, forKey: .value)
        case let .metricTens(v):
            try c.encode("metric_tens", forKey: .kind)
            try c.encode(v, forKey: .value)
        case let .standardMetricTens(v):
            try c.encode("standard_metric_tens", forKey: .kind)
            try c.encode(v, forKey: .value)
        case .vfr:
            try c.encode("vfr", forKey: .kind)
        case let .vfrAltitudeHundredsFt(v):
            try c.encode("vfr_altitude_hundreds_ft", forKey: .kind)
            try c.encode(v, forKey: .value)
        }
    }

    /// Whether an IFR plan flies this altitude VFR.
    public var isVfrAltitude: Bool {
        if case .vfrAltitudeHundredsFt = self { true } else { false }
    }

    public var icaoString: String {
        switch self {
        case let .altitudeHundredsFt(v): return String(format: "A%03d", v)
        case let .flightLevel(v): return String(format: "F%03d", v)
        case let .metricTens(v): return String(format: "M%04d", v)
        case let .standardMetricTens(v): return String(format: "S%04d", v)
        case .vfr: return "VFR"
        case let .vfrAltitudeHundredsFt(v): return String(format: "VFR/%03d", v)
        }
    }
}

public struct VehiclePerformance: Codable, Sendable, Equatable {
    public var cruiseSpeed: CruisingSpeed
    public var defaultLevel: CruisingLevel
    public var defaultFlightRules: FlightRules
    public var fuelFlowLph: Double
    public var usableFuelL: Double?

    public init(
        cruiseSpeed: CruisingSpeed = .knots(115),
        defaultLevel: CruisingLevel = .altitudeHundredsFt(55),
        defaultFlightRules: FlightRules = .vfr,
        fuelFlowLph: Double = 34.0,
        usableFuelL: Double? = 200.0
    ) {
        self.cruiseSpeed = cruiseSpeed
        self.defaultLevel = defaultLevel
        self.defaultFlightRules = defaultFlightRules
        self.fuelFlowLph = fuelFlowLph
        self.usableFuelL = usableFuelL
    }

    enum CodingKeys: String, CodingKey {
        case cruiseSpeed = "cruise_speed"
        case defaultLevel = "default_level"
        case defaultFlightRules = "default_flight_rules"
        case fuelFlowLph = "fuel_flow_lph"
        case usableFuelL = "usable_fuel_l"
    }
}

public struct UserVehicle: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var ownerUserId: String
    public var displayName: String
    public var isDefault: Bool
    public var identity: VehicleIdentity
    public var avionics: AvionicsEquipment
    public var field18Defaults: Field18Defaults
    public var sar: SurvivalAndAppearance
    public var performance: VehiclePerformance

    public init(
        id: String,
        ownerUserId: String,
        displayName: String,
        isDefault: Bool = false,
        identity: VehicleIdentity,
        avionics: AvionicsEquipment = AvionicsEquipment(),
        field18Defaults: Field18Defaults = Field18Defaults(),
        sar: SurvivalAndAppearance = SurvivalAndAppearance(),
        performance: VehiclePerformance = VehiclePerformance()
    ) {
        self.id = id
        self.ownerUserId = ownerUserId
        self.displayName = displayName
        self.isDefault = isDefault
        self.identity = identity
        self.avionics = avionics
        self.field18Defaults = field18Defaults
        self.sar = sar
        self.performance = performance
    }

    enum CodingKeys: String, CodingKey {
        case id
        case ownerUserId = "owner_user_id"
        case displayName = "display_name"
        case isDefault = "is_default"
        case identity
        case avionics
        case field18Defaults = "field18_defaults"
        case sar
        case performance
    }
}

// MARK: - ICAO Flight Plan & Lifecycle (Items 7-19, Groups A-I)

public enum Item7AircraftId: Codable, Sendable, Equatable {
    case registration(String)
    case callsign(callsign: String, registration: String?)

    private struct CallsignValue: Codable {
        var callsign: String
        var registration: String?
    }

    private enum CodingKeys: String, CodingKey { case kind, value }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "callsign":
            let v = try c.decode(CallsignValue.self, forKey: .value)
            self = .callsign(callsign: v.callsign, registration: v.registration)
        default:
            self = .registration(try c.decode(String.self, forKey: .value))
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .registration(reg):
            try c.encode("registration", forKey: .kind)
            try c.encode(reg, forKey: .value)
        case let .callsign(cs, reg):
            try c.encode("callsign", forKey: .kind)
            try c.encode(CallsignValue(callsign: cs, registration: reg), forKey: .value)
        }
    }

    public var item7Code: String {
        switch self {
        case let .registration(r): return r
        case let .callsign(cs, _): return cs
        }
    }

    public var isCallsign: Bool {
        if case .callsign = self { return true }
        return false
    }
}

public enum AerodromeLocation: Codable, Sendable, Equatable {
    case airportIdentifier(String)
    case significantPoint(String)
    case afil
    case zzzz
    case latLon(String)
    case frd(String)

    private enum CodingKeys: String, CodingKey { case kind, value }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "significant_point": self = .significantPoint(try c.decode(String.self, forKey: .value))
        case "afil": self = .afil
        case "zzzz": self = .zzzz
        case "lat_lon": self = .latLon(try c.decode(String.self, forKey: .value))
        case "frd": self = .frd(try c.decode(String.self, forKey: .value))
        default: self = .airportIdentifier(try c.decode(String.self, forKey: .value))
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .airportIdentifier(v):
            try c.encode("airport_identifier", forKey: .kind); try c.encode(v, forKey: .value)
        case let .significantPoint(v):
            try c.encode("significant_point", forKey: .kind); try c.encode(v, forKey: .value)
        case .afil:
            try c.encode("afil", forKey: .kind)
        case .zzzz:
            try c.encode("zzzz", forKey: .kind)
        case let .latLon(v):
            try c.encode("lat_lon", forKey: .kind); try c.encode(v, forKey: .value)
        case let .frd(v):
            try c.encode("frd", forKey: .kind); try c.encode(v, forKey: .value)
        }
    }

    public var icaoString: String {
        switch self {
        case let .airportIdentifier(s), let .significantPoint(s), let .latLon(s), let .frd(s): return s
        case .afil: return "AFIL"
        case .zzzz: return "ZZZZ"
        }
    }
}

public struct DurationHm: Codable, Sendable, Equatable {
    public var totalMinutes: UInt16

    public init(totalMinutes: UInt16) {
        self.totalMinutes = totalMinutes
    }

    public var hhmmString: String {
        let hours = min(totalMinutes / 60, 99)
        let mins = totalMinutes % 60
        return String(format: "%02d%02d", hours, mins)
    }

    enum CodingKeys: String, CodingKey {
        case totalMinutes = "total_minutes"
    }
}

public struct DepartureSchedule: Codable, Sendable, Equatable {
    public var departureUtcUnix: Int64?
    public var tzOffsetMinutes: Int32
    public var tzLabel: String

    public init(departureUtcUnix: Int64? = nil, tzOffsetMinutes: Int32 = 0, tzLabel: String = "UTC") {
        self.departureUtcUnix = departureUtcUnix
        self.tzOffsetMinutes = tzOffsetMinutes
        self.tzLabel = tzLabel
    }

    enum CodingKeys: String, CodingKey {
        case departureUtcUnix = "departure_utc_unix"
        case tzOffsetMinutes = "tz_offset_minutes"
        case tzLabel = "tz_label"
    }
}

public struct Field18: Codable, Sendable, Equatable {
    public var sts: [String]
    public var pbn: [String]
    public var nav: String?
    public var com: String?
    public var dat: String?
    public var sur: String?
    public var dep: String?
    public var dest: String?
    public var dof: String?
    public var reg: String?
    public var eet: [String]
    public var sel: String?
    public var typ: String?
    public var code: String?
    public var dle: [String]
    public var opr: String?
    public var orgn: String?
    public var per: String?
    public var altn: String?
    public var ralt: String?
    public var talt: String?
    public var rif: String?
    public var rmk: String?

    public init(
        sts: [String] = [], pbn: [String] = [], nav: String? = nil, com: String? = nil,
        dat: String? = nil, sur: String? = nil, dep: String? = nil, dest: String? = nil,
        dof: String? = nil, reg: String? = nil, eet: [String] = [], sel: String? = nil,
        typ: String? = nil, code: String? = nil, dle: [String] = [], opr: String? = nil,
        orgn: String? = nil, per: String? = nil, altn: String? = nil, ralt: String? = nil,
        talt: String? = nil, rif: String? = nil, rmk: String? = nil
    ) {
        self.sts = sts; self.pbn = pbn; self.nav = nav; self.com = com; self.dat = dat
        self.sur = sur; self.dep = dep; self.dest = dest; self.dof = dof; self.reg = reg
        self.eet = eet; self.sel = sel; self.typ = typ; self.code = code; self.dle = dle
        self.opr = opr; self.orgn = orgn; self.per = per; self.altn = altn; self.ralt = ralt
        self.talt = talt; self.rif = rif; self.rmk = rmk
    }
}

public struct SupplementaryInfo: Codable, Sendable, Equatable {
    public var fuelEndurance: DurationHm?
    public var personsOnBoard: String
    public var colorAndMarkings: String
    public var supplementalRemarks: String?
    public var pilotInCommand: String?
    public var sar: SurvivalAndAppearance

    public init(
        fuelEndurance: DurationHm? = nil,
        personsOnBoard: String = "",
        colorAndMarkings: String = "",
        supplementalRemarks: String? = nil,
        pilotInCommand: String? = nil,
        sar: SurvivalAndAppearance = SurvivalAndAppearance()
    ) {
        self.fuelEndurance = fuelEndurance
        self.personsOnBoard = personsOnBoard
        self.colorAndMarkings = colorAndMarkings
        self.supplementalRemarks = supplementalRemarks
        self.pilotInCommand = pilotInCommand
        self.sar = sar
    }

    enum CodingKeys: String, CodingKey {
        case fuelEndurance = "fuel_endurance"
        case personsOnBoard = "persons_on_board"
        case colorAndMarkings = "color_and_markings"
        case supplementalRemarks = "supplemental_remarks"
        case pilotInCommand = "pilot_in_command"
        case sar
    }
}

public struct IcaoFlightPlan: Codable, Sendable, Equatable {
    public var aircraftId: Item7AircraftId
    public var flightRules: FlightRules
    public var flightType: FlightType?
    public var aircraftCount: UInt8
    public var aircraftType: AircraftTypeDesignator
    public var wakeTurbulence: WakeTurbulenceCategory
    public var equipment10a: ComNavEquipment
    public var surveillance10b: SurveillanceEquipment
    public var departure: AerodromeLocation?
    public var departureSchedule: DepartureSchedule
    public var cruisingSpeed: CruisingSpeed
    public var cruisingLevel: CruisingLevel
    public var routeRaw: String
    public var destination: AerodromeLocation?
    public var totalEet: DurationHm?
    public var etaUtcUnix: Int64?
    public var alternate1: AerodromeLocation?
    public var alternate2: AerodromeLocation?
    public var field18: Field18
    public var supplementary: SupplementaryInfo
    public var pilotData: PilotContact
    public var artccCutoffOverride: ArtccCutoffGroup?

    public init(
        aircraftId: Item7AircraftId,
        flightRules: FlightRules,
        flightType: FlightType? = nil,
        aircraftCount: UInt8 = 1,
        aircraftType: AircraftTypeDesignator,
        wakeTurbulence: WakeTurbulenceCategory,
        equipment10a: ComNavEquipment,
        surveillance10b: SurveillanceEquipment,
        departure: AerodromeLocation? = nil,
        departureSchedule: DepartureSchedule = DepartureSchedule(),
        cruisingSpeed: CruisingSpeed,
        cruisingLevel: CruisingLevel,
        routeRaw: String,
        destination: AerodromeLocation? = nil,
        totalEet: DurationHm? = nil,
        etaUtcUnix: Int64? = nil,
        alternate1: AerodromeLocation? = nil,
        alternate2: AerodromeLocation? = nil,
        field18: Field18 = Field18(),
        supplementary: SupplementaryInfo = SupplementaryInfo(),
        pilotData: PilotContact = PilotContact(),
        artccCutoffOverride: ArtccCutoffGroup? = nil
    ) {
        self.aircraftId = aircraftId
        self.flightRules = flightRules
        self.flightType = flightType
        self.aircraftCount = aircraftCount
        self.aircraftType = aircraftType
        self.wakeTurbulence = wakeTurbulence
        self.equipment10a = equipment10a
        self.surveillance10b = surveillance10b
        self.departure = departure
        self.departureSchedule = departureSchedule
        self.cruisingSpeed = cruisingSpeed
        self.cruisingLevel = cruisingLevel
        self.routeRaw = routeRaw
        self.destination = destination
        self.totalEet = totalEet
        self.etaUtcUnix = etaUtcUnix
        self.alternate1 = alternate1
        self.alternate2 = alternate2
        self.field18 = field18
        self.supplementary = supplementary
        self.pilotData = pilotData
        self.artccCutoffOverride = artccCutoffOverride
    }

    /// Whether both go the same way at the same speed and level, and so take the same time.
    func isSameFlight(as other: IcaoFlightPlan) -> Bool {
        departure == other.departure && destination == other.destination && routeRaw == other.routeRaw
            && cruisingSpeed == other.cruisingSpeed && cruisingLevel == other.cruisingLevel
    }

    enum CodingKeys: String, CodingKey {
        case aircraftId = "aircraft_id"
        case flightRules = "flight_rules"
        case flightType = "flight_type"
        case aircraftCount = "aircraft_count"
        case aircraftType = "aircraft_type"
        case wakeTurbulence = "wake_turbulence"
        case equipment10a = "equipment_10a"
        case surveillance10b = "surveillance_10b"
        case departure
        case departureSchedule = "departure_schedule"
        case cruisingSpeed = "cruising_speed"
        case cruisingLevel = "cruising_level"
        case routeRaw = "route_raw"
        case destination
        case totalEet = "total_eet"
        case etaUtcUnix = "eta_utc_unix"
        case alternate1 = "alternate_1"
        case alternate2 = "alternate_2"
        case field18
        case supplementary
        case pilotData = "pilot_data"
        case artccCutoffOverride = "artcc_cutoff_override"
    }
}

public enum FilingStatus: String, Codable, Sendable, Equatable {
    case proposed = "PROPOSED"
    case active = "ACTIVE"
    case overdue = "OVERDUE"
    case closed = "CLOSED"
    case cancelled = "CANCELLED"
}

public enum ArtccCutoffGroup: String, Codable, Sendable, Equatable {
    case standard
    case anchorage
    case boston
    case indianapolisOrNewYork = "indianapolis_or_new_york"
    case guamOrHonolulu = "guam_or_honolulu"
}

public enum FlightPlanAlertKind: String, Codable, Sendable, Equatable, CaseIterable {
    case tfr = "Tfr"
    case airportRunwayRestriction = "AirportRunwayRestriction"
    case convectiveSigmet = "ConvectiveSigmet"
    case sigmet = "Sigmet"
    case weatherWatch = "WeatherWatch"
    case centerWeatherAdvisory = "CenterWeatherAdvisory"
    case airmet = "Airmet"
    case aviationWeatherWatch = "AviationWeatherWatch"
    case urgentPirep = "UrgentPirep"
    case urgentAirep = "UrgentAirep"
    case urgentPirepAirep = "UrgentPirepAirep"
    case uas = "Uas"

    public var displayName: String {
        switch self {
        case .tfr: return "TFR"
        case .airportRunwayRestriction: return "Airport / Runway"
        case .convectiveSigmet: return "Convective SIGMET"
        case .sigmet: return "SIGMET"
        case .weatherWatch: return "Weather Watch"
        case .centerWeatherAdvisory: return "Center Weather Advisory"
        case .airmet: return "AIRMET"
        case .aviationWeatherWatch: return "Aviation Weather Watch"
        case .urgentPirep: return "Urgent PIREP"
        case .urgentAirep: return "Urgent AIREP"
        case .urgentPirepAirep: return "Urgent PIREP/AIREP"
        case .uas: return "UAS"
        }
    }

    public var isHighPriority: Bool {
        switch self {
        case .tfr, .airportRunwayRestriction, .convectiveSigmet, .sigmet,
             .urgentPirep, .urgentAirep, .urgentPirepAirep:
            return true
        case .weatherWatch, .centerWeatherAdvisory, .airmet, .aviationWeatherWatch, .uas:
            return false
        }
    }
}

public struct FlightPlanAlert: Codable, Sendable, Equatable, Identifiable {
    public var alertId: String
    public var providerPlanId: String
    public var kind: FlightPlanAlertKind
    public var receivedAtUnix: Int64
    public var summary: String
    public var rawText: String?

    public var id: String { alertId }

    enum CodingKeys: String, CodingKey {
        case alertId = "alert_id"
        case providerPlanId = "provider_plan_id"
        case kind
        case receivedAtUnix = "received_at_unix"
        case summary
        case rawText = "raw_text"
    }
}

public struct FiledPlanMeta: Codable, Sendable, Equatable {
    public var providerPlanId: String
    public var status: FilingStatus
    public var filedRules: FlightRules
    public var artccGroup: ArtccCutoffGroup
    public var atcControlled: Bool
    public var beaconCode: String?
    public var actualDepartureUtc: Int64?
    public var closeArrivalLocation: String?
    public var sarActive: Bool
    public var filedAtUnix: Int64
    public var sentToAtcAtUnix: Int64?
    public var serverVersion: UInt64
    /// Flight Service `versionStamp` (17 digits, kept as text); Leidos requires it to amend or activate.
    public var versionStamp: String?
    public var lastSyncedSnapshot: IcaoFlightPlan
    public var activeAlerts: [FlightPlanAlert]
    public var lastCodedMessages: [String]

    public init(
        providerPlanId: String,
        status: FilingStatus,
        filedRules: FlightRules,
        artccGroup: ArtccCutoffGroup,
        atcControlled: Bool,
        beaconCode: String? = nil,
        actualDepartureUtc: Int64? = nil,
        closeArrivalLocation: String? = nil,
        sarActive: Bool,
        filedAtUnix: Int64,
        sentToAtcAtUnix: Int64? = nil,
        serverVersion: UInt64,
        versionStamp: String? = nil,
        lastSyncedSnapshot: IcaoFlightPlan,
        activeAlerts: [FlightPlanAlert] = [],
        lastCodedMessages: [String] = []
    ) {
        self.providerPlanId = providerPlanId
        self.status = status
        self.filedRules = filedRules
        self.artccGroup = artccGroup
        self.atcControlled = atcControlled
        self.beaconCode = beaconCode
        self.actualDepartureUtc = actualDepartureUtc
        self.closeArrivalLocation = closeArrivalLocation
        self.sarActive = sarActive
        self.filedAtUnix = filedAtUnix
        self.sentToAtcAtUnix = sentToAtcAtUnix
        self.serverVersion = serverVersion
        self.versionStamp = versionStamp
        self.lastSyncedSnapshot = lastSyncedSnapshot
        self.activeAlerts = activeAlerts
        self.lastCodedMessages = lastCodedMessages
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.providerPlanId = try c.decode(String.self, forKey: .providerPlanId)
        self.status = try c.decode(FilingStatus.self, forKey: .status)
        self.filedRules = try c.decode(FlightRules.self, forKey: .filedRules)
        self.artccGroup = try c.decode(ArtccCutoffGroup.self, forKey: .artccGroup)
        self.atcControlled = try c.decode(Bool.self, forKey: .atcControlled)
        self.beaconCode = try c.decodeIfPresent(String.self, forKey: .beaconCode)
        self.actualDepartureUtc = try c.decodeIfPresent(Int64.self, forKey: .actualDepartureUtc)
        self.closeArrivalLocation = try c.decodeIfPresent(String.self, forKey: .closeArrivalLocation)
        self.sarActive = try c.decode(Bool.self, forKey: .sarActive)
        self.filedAtUnix = try c.decode(Int64.self, forKey: .filedAtUnix)
        self.sentToAtcAtUnix = try c.decodeIfPresent(Int64.self, forKey: .sentToAtcAtUnix)
        self.serverVersion = try c.decode(UInt64.self, forKey: .serverVersion)
        self.versionStamp = try c.decodeIfPresent(String.self, forKey: .versionStamp)
        self.lastSyncedSnapshot = try c.decode(IcaoFlightPlan.self, forKey: .lastSyncedSnapshot)
        self.activeAlerts = try c.decodeIfPresent([FlightPlanAlert].self, forKey: .activeAlerts) ?? []
        self.lastCodedMessages = try c.decodeIfPresent([String].self, forKey: .lastCodedMessages) ?? []
    }

    enum CodingKeys: String, CodingKey {
        case providerPlanId = "provider_plan_id"
        case status
        case filedRules = "filed_rules"
        case artccGroup = "artcc_group"
        case atcControlled = "atc_controlled"
        case beaconCode = "beacon_code"
        case actualDepartureUtc = "actual_departure_utc"
        case closeArrivalLocation = "close_arrival_location"
        case sarActive = "sar_active"
        case filedAtUnix = "filed_at_unix"
        case sentToAtcAtUnix = "sent_to_atc_at_unix"
        case serverVersion = "server_version"
        case versionStamp = "version_stamp"
        case lastSyncedSnapshot = "last_synced_snapshot"
        case activeAlerts = "active_alerts"
        case lastCodedMessages = "last_coded_messages"
    }
}

public enum FilingState: Codable, Sendable, Equatable {
    case draft
    case filed(FiledPlanMeta)

    private enum CodingKeys: String, CodingKey { case kind, meta }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        switch try c.decode(String.self, forKey: .kind) {
        case "filed":
            self = .filed(try c.decode(FiledPlanMeta.self, forKey: .meta))
        default:
            self = .draft
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .draft:
            try c.encode("draft", forKey: .kind)
        case let .filed(meta):
            try c.encode("filed", forKey: .kind)
            try c.encode(meta, forKey: .meta)
        }
    }
}

/// Provenance of a `StandbyPlanSlot` attached to a `FlightPlanRecord`.
public enum StandbySlotSource: String, Codable, Sendable, Equatable {
    case atcAmendment = "atc_amendment"
    case pilotDraft = "pilot_draft"
    case externalImport = "external_import"
}

/// Staged alternative ICAO flight-plan payload held alongside the active plan for review, diffing, or swap.
public struct StandbyPlanSlot: Codable, Sendable, Equatable {
    public var plan: IcaoFlightPlan
    public var source: StandbySlotSource
    public var label: String
    public var note: String?
    public var updatedAtUnix: Int64

    public init(
        plan: IcaoFlightPlan,
        source: StandbySlotSource = .pilotDraft,
        label: String = "",
        note: String? = nil,
        updatedAtUnix: Int64
    ) {
        self.plan = plan
        self.source = source
        self.label = label
        self.note = note
        self.updatedAtUnix = updatedAtUnix
    }

    enum CodingKeys: String, CodingKey {
        case plan
        case source
        case label
        case note
        case updatedAtUnix = "updated_at_unix"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.plan = try c.decode(IcaoFlightPlan.self, forKey: .plan)
        self.source = try c.decodeIfPresent(StandbySlotSource.self, forKey: .source) ?? .pilotDraft
        self.label = try c.decodeIfPresent(String.self, forKey: .label) ?? ""
        self.note = try c.decodeIfPresent(String.self, forKey: .note)
        self.updatedAtUnix = try c.decode(Int64.self, forKey: .updatedAtUnix)
    }
}

/// Identifies which route slot inside a `FlightPlanRecord` is being resolved or edited.
public enum PlanSlotId: String, Codable, CaseIterable, Identifiable, Hashable, Sendable {
    case active = "active"
    case standby = "standby"
    case alternate1 = "alternate1"
    case alternate2 = "alternate2"

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .active: return "Active"
        case .standby: return "Standby"
        case .alternate1: return "Alt 1"
        case .alternate2: return "Alt 2"
        }
    }
}

/// Optional route details for Item 16 Alternate 1 or Alternate 2.
public struct AlternateRoutePlan: Codable, Sendable, Equatable {
    public var destination: AerodromeLocation
    public var routeRaw: String
    public var cruisingLevel: CruisingLevel?
    public var cruisingSpeed: CruisingSpeed?

    public init(
        destination: AerodromeLocation,
        routeRaw: String = "",
        cruisingLevel: CruisingLevel? = nil,
        cruisingSpeed: CruisingSpeed? = nil
    ) {
        self.destination = destination
        self.routeRaw = routeRaw
        self.cruisingLevel = cruisingLevel
        self.cruisingSpeed = cruisingSpeed
    }

    enum CodingKeys: String, CodingKey {
        case destination
        case routeRaw = "route_raw"
        case cruisingLevel = "cruising_level"
        case cruisingSpeed = "cruising_speed"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.destination = try c.decode(AerodromeLocation.self, forKey: .destination)
        self.routeRaw = try c.decodeIfPresent(String.self, forKey: .routeRaw) ?? ""
        self.cruisingLevel = try c.decodeIfPresent(CruisingLevel.self, forKey: .cruisingLevel)
        self.cruisingSpeed = try c.decodeIfPresent(CruisingSpeed.self, forKey: .cruisingSpeed)
    }
}

/// Serialized procedure selection intent (SID, STAR, or Approach) stored in `PlanNavExtensions`.
public struct ProcedureIntent: Codable, Sendable, Equatable {
    public var airportIdent: String
    public var procedureIdent: String
    public var runwayTransition: String?
    public var enrouteTransition: String?
    public var isVectorsToFinal: Bool
    public var includeMissedApproach: Bool

    public init(
        airportIdent: String,
        procedureIdent: String,
        runwayTransition: String? = nil,
        enrouteTransition: String? = nil,
        isVectorsToFinal: Bool = false,
        includeMissedApproach: Bool = false
    ) {
        self.airportIdent = airportIdent
        self.procedureIdent = procedureIdent
        self.runwayTransition = runwayTransition
        self.enrouteTransition = enrouteTransition
        self.isVectorsToFinal = isVectorsToFinal
        self.includeMissedApproach = includeMissedApproach
    }

    enum CodingKeys: String, CodingKey {
        case airportIdent = "airport_ident"
        case procedureIdent = "procedure_ident"
        case runwayTransition = "runway_transition"
        case enrouteTransition = "enroute_transition"
        case isVectorsToFinal = "is_vectors_to_final"
        case includeMissedApproach = "include_missed_approach"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.airportIdent = try c.decode(String.self, forKey: .airportIdent)
        self.procedureIdent = try c.decode(String.self, forKey: .procedureIdent)
        self.runwayTransition = try c.decodeIfPresent(String.self, forKey: .runwayTransition)
        self.enrouteTransition = try c.decodeIfPresent(String.self, forKey: .enrouteTransition)
        self.isVectorsToFinal = try c.decodeIfPresent(Bool.self, forKey: .isVectorsToFinal) ?? false
        self.includeMissedApproach = try c.decodeIfPresent(Bool.self, forKey: .includeMissedApproach) ?? false
    }
}

/// Per-waypoint FMS navigation constraint override stored alongside the ICAO plan.
public struct WaypointNavOverride: Codable, Sendable, Equatable {
    /// Text of the waypoint in the ICAO route.
    public var ident: String
    /// How often that text comes earlier in the route.
    public var occurrence: UInt32
    public var altitudeConstraintRaw: String?
    public var flyOver: Bool
    public var turnDirection: String?
    /// Time to cross the waypoint, in Unix seconds.
    public var totUtcS: Int64?
    /// Position of a coordinate waypoint, which the route text rounds to a minute.
    public var exactPosition: ExactPosition?
    /// Identifier of a coordinate waypoint.
    public var label: String?
    /// Name of a coordinate waypoint.
    public var name: String?

    /// A position in units of 1e-7 degree.
    public struct ExactPosition: Codable, Sendable, Equatable {
        public var latitudeE7: Int32
        public var longitudeE7: Int32

        enum CodingKeys: String, CodingKey {
            case latitudeE7 = "latitude_e7"
            case longitudeE7 = "longitude_e7"
        }
    }

    enum CodingKeys: String, CodingKey {
        case ident
        case occurrence
        case altitudeConstraintRaw = "altitude_constraint_raw"
        case flyOver = "fly_over"
        case turnDirection = "turn_direction"
        case totUtcS = "tot_utc_s"
        case exactPosition = "exact_position"
        case label
        case name
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.ident = try c.decode(String.self, forKey: .ident)
        self.occurrence = try c.decodeIfPresent(UInt32.self, forKey: .occurrence) ?? 0
        self.altitudeConstraintRaw = try c.decodeIfPresent(String.self, forKey: .altitudeConstraintRaw)
        self.flyOver = try c.decodeIfPresent(Bool.self, forKey: .flyOver) ?? false
        self.turnDirection = try c.decodeIfPresent(String.self, forKey: .turnDirection)
        self.totUtcS = try c.decodeIfPresent(Int64.self, forKey: .totUtcS)
        self.exactPosition = try c.decodeIfPresent(ExactPosition.self, forKey: .exactPosition)
        self.label = try c.decodeIfPresent(String.self, forKey: .label)
        self.name = try c.decodeIfPresent(String.self, forKey: .name)
    }
}

/// Non-ICAO FMS/navigation metadata persisted alongside a `FlightPlanRecord`.
public struct PlanNavExtensions: Codable, Sendable, Equatable {
    public var destinationRunway: String?
    public var sid: ProcedureIntent?
    public var star: ProcedureIntent?
    public var approach: ProcedureIntent?
    public var waypointOverrides: [WaypointNavOverride]

    public init(
        destinationRunway: String? = nil,
        sid: ProcedureIntent? = nil,
        star: ProcedureIntent? = nil,
        approach: ProcedureIntent? = nil,
        waypointOverrides: [WaypointNavOverride] = []
    ) {
        self.destinationRunway = destinationRunway
        self.sid = sid
        self.star = star
        self.approach = approach
        self.waypointOverrides = waypointOverrides
    }

    enum CodingKeys: String, CodingKey {
        case destinationRunway = "destination_runway"
        case sid
        case star
        case approach
        case waypointOverrides = "waypoint_overrides"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.destinationRunway = try c.decodeIfPresent(String.self, forKey: .destinationRunway)
        self.sid = try c.decodeIfPresent(ProcedureIntent.self, forKey: .sid)
        self.star = try c.decodeIfPresent(ProcedureIntent.self, forKey: .star)
        self.approach = try c.decodeIfPresent(ProcedureIntent.self, forKey: .approach)
        self.waypointOverrides = try c.decodeIfPresent([WaypointNavOverride].self, forKey: .waypointOverrides) ?? []
    }
}

public struct FlightPlanRecord: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var ownerUserId: String
    public var aircraftId: String
    public var linkedNavRouteId: String?
    public var plan: IcaoFlightPlan
    public var filing: FilingState
    public var standby: StandbyPlanSlot?
    public var alternate1Route: AlternateRoutePlan?
    public var alternate2Route: AlternateRoutePlan?
    public var navExtensions: PlanNavExtensions
    /// What the pilot has told Washington Center about a plan that enters the DC FRZ.
    public var dcFrzCall: DcFrzCall?
    public var createdAtUnix: Int64
    public var updatedAtUnix: Int64

    public init(
        id: String,
        ownerUserId: String,
        aircraftId: String,
        linkedNavRouteId: String? = nil,
        plan: IcaoFlightPlan,
        filing: FilingState,
        standby: StandbyPlanSlot? = nil,
        alternate1Route: AlternateRoutePlan? = nil,
        alternate2Route: AlternateRoutePlan? = nil,
        navExtensions: PlanNavExtensions = PlanNavExtensions(),
        dcFrzCall: DcFrzCall? = nil,
        createdAtUnix: Int64,
        updatedAtUnix: Int64
    ) {
        self.id = id
        self.ownerUserId = ownerUserId
        self.aircraftId = aircraftId
        self.linkedNavRouteId = linkedNavRouteId
        self.plan = plan
        self.filing = filing
        self.standby = standby
        self.alternate1Route = alternate1Route
        self.alternate2Route = alternate2Route
        self.navExtensions = navExtensions
        self.dcFrzCall = dcFrzCall
        self.createdAtUnix = createdAtUnix
        self.updatedAtUnix = updatedAtUnix
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decode(String.self, forKey: .id)
        self.ownerUserId = try c.decode(String.self, forKey: .ownerUserId)
        self.aircraftId = try c.decode(String.self, forKey: .aircraftId)
        self.linkedNavRouteId = try c.decodeIfPresent(String.self, forKey: .linkedNavRouteId)
        self.plan = try c.decode(IcaoFlightPlan.self, forKey: .plan)
        self.filing = try c.decode(FilingState.self, forKey: .filing)
        self.standby = try c.decodeIfPresent(StandbyPlanSlot.self, forKey: .standby)
        self.alternate1Route = try c.decodeIfPresent(AlternateRoutePlan.self, forKey: .alternate1Route)
        self.alternate2Route = try c.decodeIfPresent(AlternateRoutePlan.self, forKey: .alternate2Route)
        self.navExtensions = try c.decodeIfPresent(PlanNavExtensions.self, forKey: .navExtensions) ?? PlanNavExtensions()
        self.dcFrzCall = try c.decodeIfPresent(DcFrzCall.self, forKey: .dcFrzCall)
        self.createdAtUnix = try c.decode(Int64.self, forKey: .createdAtUnix)
        self.updatedAtUnix = try c.decode(Int64.self, forKey: .updatedAtUnix)
    }

    enum CodingKeys: String, CodingKey {
        case id
        case ownerUserId = "owner_user_id"
        case aircraftId = "aircraft_id"
        case linkedNavRouteId = "linked_nav_route_id"
        case plan
        case filing
        case standby
        case alternate1Route = "alternate_1_route"
        case alternate2Route = "alternate_2_route"
        case navExtensions = "nav_extensions"
        case dcFrzCall = "dc_frz_call"
        case createdAtUnix = "created_at_unix"
        case updatedAtUnix = "updated_at_unix"
    }
}

// MARK: - Lifecycle Actions (snake_case Serde tag = "action")

public enum FilingAction: Encodable, Sendable {
    case file(providerPlanId: String, beaconCode: String?)
    case amend(proposedPlan: IcaoFlightPlan)
    case activate(departureUtcUnix: Int64)
    case cancel
    case close(arrivalLocation: String?)
    case markAtcControlled(activatedByAtc: Bool)
    case applyClockTick

    private enum CodingKeys: String, CodingKey {
        case action
        case providerPlanId = "provider_plan_id"
        case beaconCode = "beacon_code"
        case proposedPlan = "proposed_plan"
        case departureUtcUnix = "departure_utc_unix"
        case arrivalLocation = "arrival_location"
        case activatedByAtc = "activated_by_atc"
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .file(providerPlanId, beaconCode):
            try c.encode("file", forKey: .action)
            try c.encode(providerPlanId, forKey: .providerPlanId)
            try c.encode(beaconCode, forKey: .beaconCode)
        case let .amend(proposedPlan):
            try c.encode("amend", forKey: .action)
            try c.encode(proposedPlan, forKey: .proposedPlan)
        case let .activate(departureUtcUnix):
            try c.encode("activate", forKey: .action)
            try c.encode(departureUtcUnix, forKey: .departureUtcUnix)
        case .cancel:
            try c.encode("cancel", forKey: .action)
        case let .close(arrivalLocation):
            try c.encode("close", forKey: .action)
            try c.encode(arrivalLocation, forKey: .arrivalLocation)
        case let .markAtcControlled(activatedByAtc):
            try c.encode("mark_atc_controlled", forKey: .action)
            try c.encode(activatedByAtc, forKey: .activatedByAtc)
        case .applyClockTick:
            try c.encode("apply_clock_tick", forKey: .action)
        }
    }
}

// MARK: - Headless ViewModels (camelCase top-level structs, snake_case action fields)

public struct PilotProfileEditorState: Codable, Sendable, Equatable {
    public var profile: PilotProfile
    public var issues: [ValidationIssue]
    public var canSave: Bool
    public var pilotDataPreview: String
    public var picPreview: String?
}

public enum PilotProfileEditorAction: Encodable, Sendable {
    case load(profile: PilotProfile)
    case setFullName(String)
    case setPhone(String)
    case setHomeBase(String)
    case setHomeBasePhone(String)
    case setTimezone(offsetMinutes: Int32, label: String)
    case setProviderAccount(providerKey: String, username: String)

    private enum CodingKeys: String, CodingKey {
        case action, profile, value, label, username
        case offsetMinutes = "offset_minutes"
        case providerKey = "provider_key"
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .load(profile):
            try c.encode("load", forKey: .action); try c.encode(profile, forKey: .profile)
        case let .setFullName(v):
            try c.encode("setFullName", forKey: .action); try c.encode(v, forKey: .value)
        case let .setPhone(v):
            try c.encode("setPhone", forKey: .action); try c.encode(v, forKey: .value)
        case let .setHomeBase(v):
            try c.encode("setHomeBase", forKey: .action); try c.encode(v, forKey: .value)
        case let .setHomeBasePhone(v):
            try c.encode("setHomeBasePhone", forKey: .action); try c.encode(v, forKey: .value)
        case let .setTimezone(offsetMinutes, label):
            try c.encode("setTimezone", forKey: .action)
            try c.encode(offsetMinutes, forKey: .offsetMinutes)
            try c.encode(label, forKey: .label)
        case let .setProviderAccount(providerKey, username):
            try c.encode("setProviderAccount", forKey: .action)
            try c.encode(providerKey, forKey: .providerKey)
            try c.encode(username, forKey: .username)
        }
    }
}

public struct IcaoCodeDoc: Codable, Sendable, Equatable, Identifiable {
    public var code: String
    public var title: String
    public var detail: String
    public var reference: String
    public var common: Bool

    public var id: String { code }

    public init(code: String, title: String, detail: String, reference: String, common: Bool) {
        self.code = code
        self.title = title
        self.detail = detail
        self.reference = reference
        self.common = common
    }
}

public struct IcaoCodeCatalog: Codable, Sendable, Equatable {
    public var wakeTurbulence: [IcaoCodeDoc]
    public var comNav: [IcaoCodeDoc]
    public var transponder: [IcaoCodeDoc]
    public var adsb1090: [IcaoCodeDoc]
    public var adsbUat: [IcaoCodeDoc]
    public var adsbVdl4: [IcaoCodeDoc]
    public var adsc: [IcaoCodeDoc]
    public var surveillanceNil: IcaoCodeDoc
    public var fieldGuides: [IcaoCodeDoc]

    public init(
        wakeTurbulence: [IcaoCodeDoc],
        comNav: [IcaoCodeDoc],
        transponder: [IcaoCodeDoc],
        adsb1090: [IcaoCodeDoc],
        adsbUat: [IcaoCodeDoc],
        adsbVdl4: [IcaoCodeDoc],
        adsc: [IcaoCodeDoc],
        surveillanceNil: IcaoCodeDoc,
        fieldGuides: [IcaoCodeDoc]
    ) {
        self.wakeTurbulence = wakeTurbulence
        self.comNav = comNav
        self.transponder = transponder
        self.adsb1090 = adsb1090
        self.adsbUat = adsbUat
        self.adsbVdl4 = adsbVdl4
        self.adsc = adsc
        self.surveillanceNil = surveillanceNil
        self.fieldGuides = fieldGuides
    }

    public static let empty = IcaoCodeCatalog(
        wakeTurbulence: [],
        comNav: [],
        transponder: [],
        adsb1090: [],
        adsbUat: [],
        adsbVdl4: [],
        adsc: [],
        surveillanceNil: IcaoCodeDoc(
            code: "N",
            title: "NIL",
            detail: "",
            reference: "",
            common: true
        ),
        fieldGuides: []
    )

    public func wakeDoc(for category: WakeTurbulenceCategory) -> IcaoCodeDoc? {
        wakeTurbulence.first { $0.code == category.rawValue }
    }

    public func comNavDoc(for code: ComNavCode) -> IcaoCodeDoc? {
        comNav.first { $0.code == code.rawValue }
    }

    public func transponderDoc(for code: TransponderCode) -> IcaoCodeDoc? {
        transponder.first { $0.code == code.rawValue }
    }

    public func adsb1090Doc(for code: Adsb1090Code) -> IcaoCodeDoc? {
        adsb1090.first { $0.code == code.rawValue }
    }

    public func adsbUatDoc(for code: AdsbUatCode) -> IcaoCodeDoc? {
        adsbUat.first { $0.code == code.rawValue }
    }

    public func adsbVdl4Doc(for code: AdsbVdl4Code) -> IcaoCodeDoc? {
        adsbVdl4.first { $0.code == code.rawValue }
    }

    public func adscDoc(for code: String) -> IcaoCodeDoc? {
        let up = code.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        return adsc.first { $0.code == up }
    }
}

public struct VehicleEditorState: Codable, Sendable, Equatable {
    public var vehicle: UserVehicle
    public var requiresTypDescription: Bool
    public var encoded10aPreview: String
    public var encoded10bPreview: String
    public var encodedField18Preview: String
    public var wakeTurbulenceHint: String?
    public var issues: [ValidationIssue]
    public var canSave: Bool

    public init(
        vehicle: UserVehicle,
        requiresTypDescription: Bool,
        encoded10aPreview: String,
        encoded10bPreview: String,
        encodedField18Preview: String = "",
        wakeTurbulenceHint: String? = nil,
        issues: [ValidationIssue],
        canSave: Bool
    ) {
        self.vehicle = vehicle
        self.requiresTypDescription = requiresTypDescription
        self.encoded10aPreview = encoded10aPreview
        self.encoded10bPreview = encoded10bPreview
        self.encodedField18Preview = encodedField18Preview
        self.wakeTurbulenceHint = wakeTurbulenceHint
        self.issues = issues
        self.canSave = canSave
    }
}

public enum VehicleEditorAction: Encodable, Sendable {
    case load(vehicle: UserVehicle)
    case setDisplayName(String)
    case setRegistration(String)
    case setDefaultCallsign(String)
    case setAircraftType(code: String, typDescription: String?, autoWake: Bool)
    case setWakeTurbulence(WakeTurbulenceCategory)
    case setIcao24Hex(String)
    case setHomeBase(String)
    case setComNavCode(code: ComNavCode, installed: Bool, serviceable: Bool)
    case setTransponder(EquipmentToggle<TransponderCode>?)
    case setAdsb1090(EquipmentToggle<Adsb1090Code>?)
    case setAdsbUat(EquipmentToggle<AdsbUatCode>?)
    case setAdsbVdl4(EquipmentToggle<AdsbVdl4Code>?)
    case setAdscFans(Bool?)
    case setAdscAtn(Bool?)
    case setColorAndMarkings(String)
    case setEmergencyRadios(vhf: Bool, uhf: Bool, elba: Bool)
    case setSurvivalEquipment(polar: Bool, desert: Bool, maritime: Bool, jungle: Bool)
    case setJackets(light: Bool, fluorescent: Bool, uhf: Bool, vhf: Bool)
    case setDinghies(Dinghies?)
    case setPerformance(
        speedIcao: String,
        levelIcao: String,
        defaultRules: FlightRules,
        fuelFlowLph: Double,
        usableFuelL: Double?
    )
    case setField18Default(tag: String, value: String)

    private enum CodingKeys: String, CodingKey {
        case action, vehicle, value, code, wake, installed, serviceable, transponder, adsb, state, tag
        case vhf, uhf, elba, polar, desert, maritime, jungle, light, fluorescent, dinghies
        case typDescription = "typ_description"
        case autoWake = "auto_wake"
        case speedIcao = "speed_icao"
        case levelIcao = "level_icao"
        case defaultRules = "default_rules"
        case fuelFlowLph = "fuel_flow_lph"
        case usableFuelL = "usable_fuel_l"
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .load(vehicle):
            try c.encode("load", forKey: .action); try c.encode(vehicle, forKey: .vehicle)
        case let .setDisplayName(v):
            try c.encode("setDisplayName", forKey: .action); try c.encode(v, forKey: .value)
        case let .setRegistration(v):
            try c.encode("setRegistration", forKey: .action); try c.encode(v, forKey: .value)
        case let .setDefaultCallsign(v):
            try c.encode("setDefaultCallsign", forKey: .action); try c.encode(v, forKey: .value)
        case let .setAircraftType(code, typDescription, autoWake):
            try c.encode("setAircraftType", forKey: .action)
            try c.encode(code, forKey: .code)
            try c.encode(typDescription, forKey: .typDescription)
            try c.encode(autoWake, forKey: .autoWake)
        case let .setWakeTurbulence(wake):
            try c.encode("setWakeTurbulence", forKey: .action); try c.encode(wake, forKey: .wake)
        case let .setIcao24Hex(v):
            try c.encode("setIcao24Hex", forKey: .action); try c.encode(v, forKey: .value)
        case let .setHomeBase(v):
            try c.encode("setHomeBase", forKey: .action); try c.encode(v, forKey: .value)
        case let .setComNavCode(code, installed, serviceable):
            try c.encode("setComNavCode", forKey: .action)
            try c.encode(code, forKey: .code)
            try c.encode(installed, forKey: .installed)
            try c.encode(serviceable, forKey: .serviceable)
        case let .setTransponder(xpdr):
            try c.encode("setTransponder", forKey: .action); try c.encode(xpdr, forKey: .transponder)
        case let .setAdsb1090(adsb):
            try c.encode("setAdsb1090", forKey: .action); try c.encode(adsb, forKey: .adsb)
        case let .setAdsbUat(adsb):
            try c.encode("setAdsbUat", forKey: .action); try c.encode(adsb, forKey: .adsb)
        case let .setAdsbVdl4(adsb):
            try c.encode("setAdsbVdl4", forKey: .action); try c.encode(adsb, forKey: .adsb)
        case let .setAdscFans(state):
            try c.encode("setAdscFans", forKey: .action); try c.encode(state, forKey: .state)
        case let .setAdscAtn(state):
            try c.encode("setAdscAtn", forKey: .action); try c.encode(state, forKey: .state)
        case let .setColorAndMarkings(v):
            try c.encode("setColorAndMarkings", forKey: .action); try c.encode(v, forKey: .value)
        case let .setEmergencyRadios(vhf, uhf, elba):
            try c.encode("setEmergencyRadios", forKey: .action)
            try c.encode(vhf, forKey: .vhf); try c.encode(uhf, forKey: .uhf); try c.encode(elba, forKey: .elba)
        case let .setSurvivalEquipment(polar, desert, maritime, jungle):
            try c.encode("setSurvivalEquipment", forKey: .action)
            try c.encode(polar, forKey: .polar); try c.encode(desert, forKey: .desert)
            try c.encode(maritime, forKey: .maritime); try c.encode(jungle, forKey: .jungle)
        case let .setJackets(light, fluorescent, uhf, vhf):
            try c.encode("setJackets", forKey: .action)
            try c.encode(light, forKey: .light); try c.encode(fluorescent, forKey: .fluorescent)
            try c.encode(uhf, forKey: .uhf); try c.encode(vhf, forKey: .vhf)
        case let .setDinghies(dinghies):
            try c.encode("setDinghies", forKey: .action); try c.encode(dinghies, forKey: .dinghies)
        case let .setPerformance(speedIcao, levelIcao, defaultRules, fuelFlowLph, usableFuelL):
            try c.encode("setPerformance", forKey: .action)
            try c.encode(speedIcao, forKey: .speedIcao)
            try c.encode(levelIcao, forKey: .levelIcao)
            try c.encode(defaultRules, forKey: .defaultRules)
            try c.encode(fuelFlowLph, forKey: .fuelFlowLph)
            try c.encode(usableFuelL, forKey: .usableFuelL)
        case let .setField18Default(tag, value):
            try c.encode("setField18Default", forKey: .action)
            try c.encode(tag, forKey: .tag)
            try c.encode(value, forKey: .value)
        }
    }
}

public struct ActionCapability: Codable, Sendable, Equatable, Identifiable {
    public var action: String
    public var label: String
    public var enabled: Bool
    /// Flight Service must not get this plan, so neither signing in nor another entry helps.
    public var refused: Bool
    public var disabledReason: String?

    public var id: String { action }
}

public struct FlightPlanFormState: Codable, Sendable, Equatable {
    public var record: FlightPlanRecord
    public var authGate: AuthSessionGate
    public var authBlockedReason: String?
    public var canEditFlightRules: Bool
    public var allowVfrNnnLevel: Bool
    /// Level that changes an IFR plan between `Annn` and `VFR/nnn` at the same altitude.
    public var otherVfrLevel: String?
    public var requiresDepField18: Bool
    public var requiresDestField18: Bool
    public var requiresAltnField18: Bool
    public var requiresTypField18: Bool
    public var requiresRegField18: Bool
    public var encoded10a: String
    public var encoded10b: String
    public var encodedField18: String
    public var zuluDeparturePreview: String?
    public var localDeparturePreview: String?
    public var field18RmkHint: String
    public var supplementalRmkHint: String
    public var capabilities: [ActionCapability]
    public var issues: [ValidationIssue]
    public var hasStandby: Bool
    public var standbyIssues: [ValidationIssue]
    public var standbyDiffSummary: [String]
    public var hasUnfiledLocalChanges: Bool
    public var filedDiffSummary: [String]
    /// Filing by phone, when the plan enters the DC FRZ.
    public var dcFrz: DcFrzFilingView?

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.record = try c.decode(FlightPlanRecord.self, forKey: .record)
        self.authGate = try c.decode(AuthSessionGate.self, forKey: .authGate)
        self.authBlockedReason = try c.decodeIfPresent(String.self, forKey: .authBlockedReason)
        self.canEditFlightRules = try c.decode(Bool.self, forKey: .canEditFlightRules)
        self.allowVfrNnnLevel = try c.decode(Bool.self, forKey: .allowVfrNnnLevel)
        self.otherVfrLevel = try c.decodeIfPresent(String.self, forKey: .otherVfrLevel)
        self.requiresDepField18 = try c.decode(Bool.self, forKey: .requiresDepField18)
        self.requiresDestField18 = try c.decode(Bool.self, forKey: .requiresDestField18)
        self.requiresAltnField18 = try c.decode(Bool.self, forKey: .requiresAltnField18)
        self.requiresTypField18 = try c.decode(Bool.self, forKey: .requiresTypField18)
        self.requiresRegField18 = try c.decode(Bool.self, forKey: .requiresRegField18)
        self.encoded10a = try c.decode(String.self, forKey: .encoded10a)
        self.encoded10b = try c.decode(String.self, forKey: .encoded10b)
        self.encodedField18 = try c.decode(String.self, forKey: .encodedField18)
        self.zuluDeparturePreview = try c.decodeIfPresent(String.self, forKey: .zuluDeparturePreview)
        self.localDeparturePreview = try c.decodeIfPresent(String.self, forKey: .localDeparturePreview)
        self.field18RmkHint = try c.decode(String.self, forKey: .field18RmkHint)
        self.supplementalRmkHint = try c.decode(String.self, forKey: .supplementalRmkHint)
        self.capabilities = try c.decode([ActionCapability].self, forKey: .capabilities)
        self.issues = try c.decode([ValidationIssue].self, forKey: .issues)
        self.hasStandby = try c.decodeIfPresent(Bool.self, forKey: .hasStandby) ?? false
        self.standbyIssues = try c.decodeIfPresent([ValidationIssue].self, forKey: .standbyIssues) ?? []
        self.standbyDiffSummary = try c.decodeIfPresent([String].self, forKey: .standbyDiffSummary) ?? []
        self.hasUnfiledLocalChanges = try c.decodeIfPresent(Bool.self, forKey: .hasUnfiledLocalChanges) ?? false
        self.filedDiffSummary = try c.decodeIfPresent([String].self, forKey: .filedDiffSummary) ?? []
        self.dcFrz = try c.decodeIfPresent(DcFrzFilingView.self, forKey: .dcFrz)
    }

    public func capability(for action: String) -> ActionCapability? {
        capabilities.first { $0.action == action }
    }
}

public enum FlightPlanFormAction: Encodable, Sendable {
    case setAuthGate(AuthSessionGate)
    case setAircraftId(Item7AircraftId)
    case setFlightRules(FlightRules)
    case setFlightType(FlightType?)
    case setAircraftCount(UInt8)
    case setAircraftType(code: String, typDescription: String?)
    case setWakeTurbulence(WakeTurbulenceCategory)
    /// Equipment that may not be filed is kept and reported as an issue.
    case setEquipment(comNav: ComNavEquipment, surveillance: SurveillanceEquipment)
    case setDeparture(String)
    case setDestination(String)
    case setAlternate1(String)
    case setAlternate2(String)
    case setLocalDeparture(dateMmddyyyy: String, hhmm: String, tzOffsetMinutes: Int32, tzLabel: String)
    case applyMinutesFromNow(minutes: UInt16, tzOffsetMinutes: Int32, tzLabel: String)
    case setCruisingSpeed(String)
    case setCruisingLevel(String)
    case setRoute(String)
    case setTotalEet(String)
    case setEta(Int64?)
    case setArtccGroup(ArtccCutoffGroup?)
    case setField18Subfield(tag: String, value: String)
    case appendField18Rmk(String)
    case setFuelEndurance(String)
    case setPersonsOnBoard(String)
    case setAircraftColor(String)
    /// Plans a draft with another saved aircraft.
    case useAircraft(UserVehicle)
    case setSupplementalRemarks(String)
    case setPilotInCommand(String)
    case setEmergencyRadios(vhf: Bool, uhf: Bool, elba: Bool)
    case setSurvivalEquipment(polar: Bool, desert: Bool, maritime: Bool, jungle: Bool)
    case setLifeJackets(light: Bool, fluorescent: Bool, uhf: Bool, vhf: Bool)
    case setDinghies(Dinghies?)
    case setPilotContact(fullName: String, phone: String, homeBase: String, homeBasePhone: String?)
    case stageStandby(plan: IcaoFlightPlan, source: StandbySlotSource, label: String, note: String?)
    case duplicateActiveToStandby(label: String?)
    case setStandbyDeparture(String)
    case setStandbyDestination(String)
    case setStandbyRoute(String)
    case setStandbyCruisingSpeed(String)
    case setStandbyCruisingLevel(String)
    case setStandbyTotalEet(String)
    case promoteStandbyToActive
    case swapActiveAndStandby
    case discardStandby
    case setAlternate1Route(String)
    case setAlternate2Route(String)
    case divertToAlternate(PlanSlotId, fromPpos: String? = nil)
    case takeImportedFlight(ImportedFlight)
    case markDcFrzTextSent
    case confirmDcFrzCall
    case clearDcFrzCall

    private enum CodingKeys: String, CodingKey {
        case action, rules, count, code, wake, value, hhmm, minutes, tag, dinghies, phone, group
        case vhf, uhf, elba, polar, desert, maritime, jungle, light, fluorescent
        case plan, flight, source, label, note, slot, surveillance, vehicle
        case comNav = "com_nav"
        case authGate = "auth_gate"
        case aircraftId = "aircraft_id"
        case flightType = "flight_type"
        case typDescription = "typ_description"
        case dateMmddyyyy = "date_mmddyyyy"
        case tzOffsetMinutes = "tz_offset_minutes"
        case tzLabel = "tz_label"
        case etaUtcUnix = "eta_utc_unix"
        case fullName = "full_name"
        case homeBase = "home_base"
        case homeBasePhone = "home_base_phone"
        case fromPpos = "from_ppos"
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .setAuthGate(gate):
            try c.encode("setAuthGate", forKey: .action); try c.encode(gate, forKey: .authGate)
        case let .setAircraftId(id):
            try c.encode("setAircraftId", forKey: .action); try c.encode(id, forKey: .aircraftId)
        case let .setFlightRules(rules):
            try c.encode("setFlightRules", forKey: .action); try c.encode(rules, forKey: .rules)
        case let .setFlightType(ft):
            try c.encode("setFlightType", forKey: .action); try c.encode(ft, forKey: .flightType)
        case let .setAircraftCount(count):
            try c.encode("setAircraftCount", forKey: .action); try c.encode(count, forKey: .count)
        case let .setAircraftType(code, typ):
            try c.encode("setAircraftType", forKey: .action)
            try c.encode(code, forKey: .code); try c.encode(typ, forKey: .typDescription)
        case let .setWakeTurbulence(wake):
            try c.encode("setWakeTurbulence", forKey: .action); try c.encode(wake, forKey: .wake)
        case let .setEquipment(comNav, surveillance):
            try c.encode("setEquipment", forKey: .action)
            try c.encode(comNav, forKey: .comNav)
            try c.encode(surveillance, forKey: .surveillance)
        case let .setDeparture(v):
            try c.encode("setDeparture", forKey: .action); try c.encode(v, forKey: .value)
        case let .setDestination(v):
            try c.encode("setDestination", forKey: .action); try c.encode(v, forKey: .value)
        case let .setAlternate1(v):
            try c.encode("setAlternate1", forKey: .action); try c.encode(v, forKey: .value)
        case let .setAlternate2(v):
            try c.encode("setAlternate2", forKey: .action); try c.encode(v, forKey: .value)
        case let .setLocalDeparture(date, hhmm, tzOff, tzLabel):
            try c.encode("setLocalDeparture", forKey: .action)
            try c.encode(date, forKey: .dateMmddyyyy); try c.encode(hhmm, forKey: .hhmm)
            try c.encode(tzOff, forKey: .tzOffsetMinutes); try c.encode(tzLabel, forKey: .tzLabel)
        case let .applyMinutesFromNow(mins, tzOff, tzLabel):
            try c.encode("applyMinutesFromNow", forKey: .action)
            try c.encode(mins, forKey: .minutes)
            try c.encode(tzOff, forKey: .tzOffsetMinutes); try c.encode(tzLabel, forKey: .tzLabel)
        case let .setCruisingSpeed(v):
            try c.encode("setCruisingSpeed", forKey: .action); try c.encode(v, forKey: .value)
        case let .setCruisingLevel(v):
            try c.encode("setCruisingLevel", forKey: .action); try c.encode(v, forKey: .value)
        case let .setRoute(v):
            try c.encode("setRoute", forKey: .action); try c.encode(v, forKey: .value)
        case let .setTotalEet(hhmm):
            try c.encode("setTotalEet", forKey: .action); try c.encode(hhmm, forKey: .hhmm)
        case let .setEta(etaUtcUnix):
            try c.encode("setEta", forKey: .action); try c.encode(etaUtcUnix, forKey: .etaUtcUnix)
        case let .setArtccGroup(group):
            try c.encode("setArtccGroup", forKey: .action); try c.encode(group, forKey: .group)
        case let .setField18Subfield(tag, v):
            try c.encode("setField18Subfield", forKey: .action)
            try c.encode(tag, forKey: .tag); try c.encode(v, forKey: .value)
        case let .appendField18Rmk(v):
            try c.encode("appendField18Rmk", forKey: .action); try c.encode(v, forKey: .value)
        case let .setFuelEndurance(hhmm):
            try c.encode("setFuelEndurance", forKey: .action); try c.encode(hhmm, forKey: .hhmm)
        case let .setPersonsOnBoard(v):
            try c.encode("setPersonsOnBoard", forKey: .action); try c.encode(v, forKey: .value)
        case let .useAircraft(v):
            try c.encode("useAircraft", forKey: .action); try c.encode(v, forKey: .vehicle)
        case let .setAircraftColor(v):
            try c.encode("setAircraftColor", forKey: .action); try c.encode(v, forKey: .value)
        case let .setSupplementalRemarks(v):
            try c.encode("setSupplementalRemarks", forKey: .action); try c.encode(v, forKey: .value)
        case let .setPilotInCommand(v):
            try c.encode("setPilotInCommand", forKey: .action); try c.encode(v, forKey: .value)
        case let .setEmergencyRadios(vhf, uhf, elba):
            try c.encode("setEmergencyRadios", forKey: .action)
            try c.encode(vhf, forKey: .vhf); try c.encode(uhf, forKey: .uhf); try c.encode(elba, forKey: .elba)
        case let .setSurvivalEquipment(polar, desert, maritime, jungle):
            try c.encode("setSurvivalEquipment", forKey: .action)
            try c.encode(polar, forKey: .polar); try c.encode(desert, forKey: .desert)
            try c.encode(maritime, forKey: .maritime); try c.encode(jungle, forKey: .jungle)
        case let .setLifeJackets(light, fluorescent, uhf, vhf):
            try c.encode("setLifeJackets", forKey: .action)
            try c.encode(light, forKey: .light); try c.encode(fluorescent, forKey: .fluorescent)
            try c.encode(uhf, forKey: .uhf); try c.encode(vhf, forKey: .vhf)
        case let .setDinghies(d):
            try c.encode("setDinghies", forKey: .action); try c.encode(d, forKey: .dinghies)
        case let .setPilotContact(fullName, phone, homeBase, homeBasePhone):
            try c.encode("setPilotContact", forKey: .action)
            try c.encode(fullName, forKey: .fullName)
            try c.encode(phone, forKey: .phone)
            try c.encode(homeBase, forKey: .homeBase)
            try c.encode(homeBasePhone, forKey: .homeBasePhone)
        case let .stageStandby(plan, source, label, note):
            try c.encode("stageStandby", forKey: .action)
            try c.encode(plan, forKey: .plan)
            try c.encode(source, forKey: .source)
            try c.encode(label, forKey: .label)
            try c.encode(note, forKey: .note)
        case let .duplicateActiveToStandby(label):
            try c.encode("duplicateActiveToStandby", forKey: .action)
            try c.encode(label, forKey: .label)
        case let .setStandbyDeparture(v):
            try c.encode("setStandbyDeparture", forKey: .action); try c.encode(v, forKey: .value)
        case let .setStandbyDestination(v):
            try c.encode("setStandbyDestination", forKey: .action); try c.encode(v, forKey: .value)
        case let .setStandbyRoute(v):
            try c.encode("setStandbyRoute", forKey: .action); try c.encode(v, forKey: .value)
        case let .setStandbyCruisingSpeed(v):
            try c.encode("setStandbyCruisingSpeed", forKey: .action); try c.encode(v, forKey: .value)
        case let .setStandbyCruisingLevel(v):
            try c.encode("setStandbyCruisingLevel", forKey: .action); try c.encode(v, forKey: .value)
        case let .setStandbyTotalEet(hhmm):
            try c.encode("setStandbyTotalEet", forKey: .action); try c.encode(hhmm, forKey: .hhmm)
        case .promoteStandbyToActive:
            try c.encode("promoteStandbyToActive", forKey: .action)
        case .swapActiveAndStandby:
            try c.encode("swapActiveAndStandby", forKey: .action)
        case .discardStandby:
            try c.encode("discardStandby", forKey: .action)
        case let .setAlternate1Route(v):
            try c.encode("setAlternate1Route", forKey: .action); try c.encode(v, forKey: .value)
        case let .setAlternate2Route(v):
            try c.encode("setAlternate2Route", forKey: .action); try c.encode(v, forKey: .value)
        case let .divertToAlternate(slot, fromPpos):
            try c.encode("divertToAlternate", forKey: .action)
            try c.encode(slot, forKey: .slot)
            try c.encodeIfPresent(fromPpos, forKey: .fromPpos)
        case let .takeImportedFlight(v):
            try c.encode("takeImportedFlight", forKey: .action); try c.encode(v, forKey: .flight)
        case .markDcFrzTextSent:
            try c.encode("markDcFrzTextSent", forKey: .action)
        case .confirmDcFrzCall:
            try c.encode("confirmDcFrzCall", forKey: .action)
        case .clearDcFrzCall:
            try c.encode("clearDcFrzCall", forKey: .action)
        }
    }
}

public enum PlanListStatusBadge: String, Codable, Sendable, Equatable {
    case draft = "DRAFT"
    case proposed = "PROPOSED"
    case active = "ACTIVE"
    case overdue = "OVERDUE"
    case closed = "CLOSED"
    case cancelled = "CANCELLED"
}

public struct FlightPlanListItemView: Codable, Sendable, Equatable, Identifiable {
    public var planId: String
    public var providerPlanId: String?
    public var aircraftId: String
    public var flightRules: FlightRules
    public var routeTitle: String
    public var statusBadge: PlanListStatusBadge
    public var beaconCode: String?
    public var canRemove: Bool
    public var requiresArrivalLocationOnClose: Bool
    public var alerts: [FlightPlanAlert]
    public var hasStandby: Bool
    public var standbyLabel: String?
    public var standbyIsAtcAmendment: Bool
    public var hasUnfiledLocalChanges: Bool
    public var updatedAtUnix: Int64

    public var id: String { planId }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.planId = try c.decode(String.self, forKey: .planId)
        self.providerPlanId = try c.decodeIfPresent(String.self, forKey: .providerPlanId)
        self.aircraftId = try c.decode(String.self, forKey: .aircraftId)
        self.flightRules = try c.decode(FlightRules.self, forKey: .flightRules)
        self.routeTitle = try c.decode(String.self, forKey: .routeTitle)
        self.statusBadge = try c.decode(PlanListStatusBadge.self, forKey: .statusBadge)
        self.beaconCode = try c.decodeIfPresent(String.self, forKey: .beaconCode)
        self.canRemove = try c.decode(Bool.self, forKey: .canRemove)
        self.requiresArrivalLocationOnClose = try c.decode(Bool.self, forKey: .requiresArrivalLocationOnClose)
        self.alerts = try c.decodeIfPresent([FlightPlanAlert].self, forKey: .alerts) ?? []
        self.hasStandby = try c.decodeIfPresent(Bool.self, forKey: .hasStandby) ?? false
        self.standbyLabel = try c.decodeIfPresent(String.self, forKey: .standbyLabel)
        self.standbyIsAtcAmendment = try c.decodeIfPresent(Bool.self, forKey: .standbyIsAtcAmendment) ?? false
        self.hasUnfiledLocalChanges = try c.decodeIfPresent(Bool.self, forKey: .hasUnfiledLocalChanges) ?? false
        self.updatedAtUnix = try c.decode(Int64.self, forKey: .updatedAtUnix)
    }
}

public struct FlightPlanListView: Codable, Sendable, Equatable {
    public var items: [FlightPlanListItemView]
}

/// What a clearance or route amendment says, as read from its text.
public struct ParsedAtcAmendment: Decodable, Equatable, Sendable {
    /// Empty when the text leaves the route alone.
    public var routeRaw: String
    public var cruisingLevel: CruisingLevel?
    /// The level to keep at first, when the text gives one apart from the cruising level.
    public var initialLevel: CruisingLevel?
    public var departure: String?
    public var destination: String?
    /// What the text says beside route and level, one line each.
    public var remarks: [String]
    /// Words that were not understood. The pilot has to read them.
    public var unread: [String]
}

/// An amendment and what it makes of the plan it was read for.
public struct AtcAmendmentReading: Decodable, Equatable, Sendable {
    public var amendment: ParsedAtcAmendment
    public var plan: IcaoFlightPlan
    /// The note for the standby plan, with the initial level and the words not read.
    public var note: String
}

// MARK: - Phase 2 Exchange & Connext DTOs

public struct ExchangeWaypointDto: Codable, Sendable, Equatable {
    public var identifier: String
    public var garminType: String
    public var countryCode: String
    public var latitudeDeg: Double?
    public var longitudeDeg: Double?
    public var elevationM: Double
    public var comment: String
}

public struct ParsedExchangeRouteDto: Codable, Sendable, Equatable {
    public var formatLabel: String
    public var routeName: String
    public var tokens: [String]
    public var explicitWaypoints: [ExchangeWaypointDto]?
    /// What the text says besides its route. A file or a panel gives only the route.
    public var flight: ImportedFlight?
    /// `flight` in words.
    public var flightNote: String?
}

public struct ExportWaypointDto: Encodable, Sendable {
    public var ident: String
    public var garminType: String
    public var region: String
    public var name: String
    public var latitudeDeg: Double
    public var longitudeDeg: Double
    public var altitudeDatumM: Double
    public var altitudeLabel: String?
    public var turnBadge: String?

    public init(
        ident: String,
        garminType: String,
        region: String,
        name: String,
        latitudeDeg: Double,
        longitudeDeg: Double,
        altitudeDatumM: Double,
        altitudeLabel: String? = nil,
        turnBadge: String? = nil
    ) {
        self.ident = ident
        self.garminType = garminType
        self.region = region
        self.name = name
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
        self.altitudeDatumM = altitudeDatumM
        self.altitudeLabel = altitudeLabel
        self.turnBadge = turnBadge
    }
}

public struct EncodeFpnWaypointDto: Encodable, Sendable {
    public var ident: String
    public var latitudeDeg: Double
    public var longitudeDeg: Double
    public var isAirport: Bool
    public var isCifp: Bool
    public var airwayOrProcedureTag: String

    public init(
        ident: String,
        latitudeDeg: Double,
        longitudeDeg: Double,
        isAirport: Bool,
        isCifp: Bool,
        airwayOrProcedureTag: String
    ) {
        self.ident = ident
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
        self.isAirport = isAirport
        self.isCifp = isCifp
        self.airwayOrProcedureTag = airwayOrProcedureTag
    }
}

public struct EncodeProcTagDto: Encodable, Sendable {
    public var airportIdent: String
    public var procedureIdent: String
    public var runwayTransitionIdent: String?
    public var enrouteOrFeederTransitionIdent: String?
    public var isPartial: Bool
    public var isVectorsToFinal: Bool

    public init(
        airportIdent: String,
        procedureIdent: String,
        runwayTransitionIdent: String? = nil,
        enrouteOrFeederTransitionIdent: String? = nil,
        isPartial: Bool = false,
        isVectorsToFinal: Bool = false
    ) {
        self.airportIdent = airportIdent
        self.procedureIdent = procedureIdent
        self.runwayTransitionIdent = runwayTransitionIdent
        self.enrouteOrFeederTransitionIdent = enrouteOrFeederTransitionIdent
        self.isPartial = isPartial
        self.isVectorsToFinal = isVectorsToFinal
    }
}

public struct EncodedConnextFpnResult: Decodable, Sendable, Equatable {
    public var fpnBody: String
    public var note: String
}

public struct DecodedConnextWaypointDto: Decodable, Sendable, Equatable {
    public var ident: String
    public var latitudeDeg: Double
    public var longitudeDeg: Double
    public var hasCoords: Bool
    public var altitudeConstraint: String?
}

public struct DecodedConnextFpnResult: Decodable, Sendable, Equatable {
    public var waypoints: [DecodedConnextWaypointDto]
    public var departureTag: String?
    public var arrivalTag: String?
    public var approachTag: String?
}
