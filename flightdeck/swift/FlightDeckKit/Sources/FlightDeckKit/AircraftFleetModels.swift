import Foundation

/// Flight rules supported for ICAO route briefings (`VFR` vs `IFR`).
public enum BriefingFlightRules: String, Codable, CaseIterable, Identifiable, Sendable {
    case vfr = "VFR"
    case ifr = "IFR"

    public var id: String { rawValue }
}

/// Flight plan format sent to the Flight Service briefing relay (`/FP/routeBriefing`).
public enum BriefingPlanType: String, Codable, CaseIterable, Identifiable, Sendable {
    case icao = "ICAO"
    case domestic = "DOMESTIC"

    public var id: String { rawValue }
}

/// Pilot-managed aircraft profile storing tail number, ICAO type, and default cruise/briefing metrics.
public struct UserAircraftProfile: Codable, Equatable, Identifiable, Sendable {
    public let id: UUID
    public var tailNumber: String
    public var icaoType: String
    public var displayName: String
    public var cruiseKtas: Double
    public var fuelFlowGph: Double
    public var defaultCruiseAltitudeFt: Int
    public var defaultFlightRules: BriefingFlightRules
    public var isDefault: Bool

    public init(
        id: UUID = UUID(),
        tailNumber: String,
        icaoType: String = "C172",
        displayName: String = "",
        cruiseKtas: Double = 115.0,
        fuelFlowGph: Double = 9.0,
        defaultCruiseAltitudeFt: Int = 5500,
        defaultFlightRules: BriefingFlightRules = .vfr,
        isDefault: Bool = false
    ) {
        self.id = id
        self.tailNumber = Self.normalizeTailNumber(tailNumber)
        self.icaoType = Self.normalizeIcaoType(icaoType)
        self.displayName = displayName.trimmingCharacters(in: .whitespacesAndNewlines)
        self.cruiseKtas = min(max(cruiseKtas, 45.0), 480.0)
        self.fuelFlowGph = min(max(fuelFlowGph, 2.0), 180.0)
        self.defaultCruiseAltitudeFt = min(max(defaultCruiseAltitudeFt, 500), 45_000)
        self.defaultFlightRules = defaultFlightRules
        self.isDefault = isDefault
    }

    /// Normalizes a tail number or callsign to ICAO `[A-Z0-9]{2,7}`.
    public static func normalizeTailNumber(_ raw: String) -> String {
        let filtered = raw
            .uppercased()
            .unicodeScalars
            .filter { ($0.value >= 65 && $0.value <= 90) || ($0.value >= 48 && $0.value <= 57) }
        return String(String.UnicodeScalarView(filtered).prefix(7))
    }

    /// Normalizes an ICAO aircraft type designator (`C172`, `SR22`, `PA28`).
    public static func normalizeIcaoType(_ raw: String) -> String {
        let filtered = raw
            .uppercased()
            .unicodeScalars
            .filter { ($0.value >= 65 && $0.value <= 90) || ($0.value >= 48 && $0.value <= 57) }
        let str = String(String.UnicodeScalarView(filtered).prefix(4))
        return str.isEmpty ? "C172" : str
    }

    public var isValidTailNumber: Bool {
        let count = tailNumber.count
        return count >= 2 && count <= 7
    }

    public var shortLabel: String {
        "\(tailNumber) · \(icaoType)"
    }

    /// Maps legacy `UserAircraftProfile` into a Rust `icao-fpl` `UserVehicle` preserving its UUID & performance.
    public func toUserVehicle(ownerUserId: String) -> UserVehicle {
        let levelHundreds = UInt16(clamping: max(defaultCruiseAltitudeFt / 100, 1))
        let level: CruisingLevel = levelHundreds >= 180
            ? .flightLevel(levelHundreds)
            : .altitudeHundredsFt(levelHundreds)
        let rules: FlightRules = defaultFlightRules == .ifr ? .ifr : .vfr
        let ktasInt = min(max(Int(cruiseKtas.rounded()), 45), 480)
        let fuelLph = max(fuelFlowGph, 1.0) * 3.785411784
        let cleanType = Self.normalizeIcaoType(icaoType)
        let trimmedUser = ownerUserId.trimmingCharacters(in: .whitespacesAndNewlines)
        return UserVehicle(
            id: id.uuidString,
            ownerUserId: trimmedUser.isEmpty ? "local-draft-user" : trimmedUser,
            displayName: displayName.isEmpty ? shortLabel : displayName,
            isDefault: isDefault,
            identity: VehicleIdentity(
                registration: Self.normalizeTailNumber(tailNumber),
                aircraftType: cleanType == "ZZZZ"
                    ? .zzzz(description: displayName.isEmpty ? "Custom Aircraft" : displayName)
                    : .icao(cleanType),
                wakeTurbulence: .light
            ),
            avionics: AvionicsEquipment(),
            field18Defaults: Field18Defaults(),
            sar: SurvivalAndAppearance(),
            performance: VehiclePerformance(
                cruiseSpeed: .knots(UInt16(ktasInt)),
                defaultLevel: level,
                defaultFlightRules: rules,
                fuelFlowLph: fuelLph,
                usableFuelL: nil
            )
        )
    }

    /// Starter fleet seeded on first launch so pilots can brief immediately or customize their own tails.
    public static let starterFleet: [UserAircraftProfile] = [
        UserAircraftProfile(
            tailNumber: "N172SP",
            icaoType: "C172",
            displayName: "Skyhawk 172SP",
            cruiseKtas: 118.0,
            fuelFlowGph: 9.2,
            defaultCruiseAltitudeFt: 5500,
            defaultFlightRules: .vfr,
            isDefault: true
        ),
        UserAircraftProfile(
            tailNumber: "N22SR",
            icaoType: "SR22",
            displayName: "Cirrus SR22",
            cruiseKtas: 175.0,
            fuelFlowGph: 14.5,
            defaultCruiseAltitudeFt: 9500,
            defaultFlightRules: .ifr,
            isDefault: false
        ),
    ]
}

/// Persistent `UserDefaults`-backed fleet store shared by the EFB UI and Siri App Intents.
public final class AircraftFleetStore: @unchecked Sendable {
    private let defaults: UserDefaults
    private let storageKey: String

    public init(
        defaults: UserDefaults = .standard,
        storageKey: String = "sokoly.efb.aircraftFleet.v1"
    ) {
        self.defaults = defaults
        self.storageKey = storageKey
    }

    public func load() -> [UserAircraftProfile] {
        guard let data = defaults.data(forKey: storageKey),
              let decoded = try? JSONDecoder().decode([UserAircraftProfile].self, from: data),
              !decoded.isEmpty else {
            let seed = UserAircraftProfile.starterFleet
            save(seed)
            return seed
        }
        return normalizeDefaultInvariant(decoded)
    }

    public func save(_ fleet: [UserAircraftProfile]) {
        let normalized = normalizeDefaultInvariant(fleet)
        guard let data = try? JSONEncoder().encode(normalized) else { return }
        defaults.set(data, forKey: storageKey)
    }

    public func defaultAircraft() -> UserAircraftProfile {
        let fleet = load()
        return fleet.first(where: { $0.isDefault }) ?? fleet[0]
    }

    public func upsert(_ profile: UserAircraftProfile) -> [UserAircraftProfile] {
        var sanitized = profile
        sanitized.tailNumber = UserAircraftProfile.normalizeTailNumber(profile.tailNumber)
        sanitized.icaoType = UserAircraftProfile.normalizeIcaoType(profile.icaoType)
        guard sanitized.isValidTailNumber else {
            return load()
        }

        var fleet = load()
        if sanitized.isDefault {
            for idx in fleet.indices {
                fleet[idx].isDefault = false
            }
        }
        if let existingIdx = fleet.firstIndex(where: { $0.id == sanitized.id }) {
            fleet[existingIdx] = sanitized
        } else {
            fleet.append(sanitized)
        }
        let normalized = normalizeDefaultInvariant(fleet)
        save(normalized)
        return normalized
    }

    public func delete(id: UUID) -> [UserAircraftProfile] {
        var fleet = load()
        guard fleet.count > 1 else {
            return fleet
        }
        fleet.removeAll { $0.id == id }
        let normalized = normalizeDefaultInvariant(fleet)
        save(normalized)
        return normalized
    }

    public func setDefault(id: UUID) -> [UserAircraftProfile] {
        var fleet = load()
        guard fleet.contains(where: { $0.id == id }) else {
            return fleet
        }
        for idx in fleet.indices {
            fleet[idx].isDefault = (fleet[idx].id == id)
        }
        save(fleet)
        return fleet
    }

    private func normalizeDefaultInvariant(_ fleet: [UserAircraftProfile]) -> [UserAircraftProfile] {
        guard !fleet.isEmpty else { return UserAircraftProfile.starterFleet }
        var out = fleet
        if !out.contains(where: { $0.isDefault }) {
            out[0].isDefault = true
        } else {
            var seenDefault = false
            for idx in out.indices {
                if out[idx].isDefault {
                    if seenDefault {
                        out[idx].isDefault = false
                    } else {
                        seenDefault = true
                    }
                }
            }
        }
        return out
    }
}

public extension UserVehicle {
    /// Projects a Rust `UserVehicle` into a lightweight `UserAircraftProfile` summary for legacy callers & Siri intents.
    func toLegacyAircraftProfile() -> UserAircraftProfile {
        let stableUuid = UUID(uuidString: id) ?? UUID()
        let ktas: Double = switch performance.cruiseSpeed {
        case let .knots(k): Double(k)
        case let .mach(m): Double(m) * 5.76
        }
        let altFt: Int = switch performance.defaultLevel {
        case let .altitudeHundredsFt(h), let .flightLevel(h), let .vfrAltitudeHundredsFt(h):
            Int(h) * 100
        case let .metricTens(m), let .standardMetricTens(m):
            Int((Double(m) * 32.8084).rounded())
        case .vfr:
            5500
        }
        let rawGph = performance.fuelFlowLph / 3.785411784
        let roundedGph = (rawGph * 10_000.0).rounded() / 10_000.0
        return UserAircraftProfile(
            id: stableUuid,
            tailNumber: identity.registration,
            icaoType: identity.aircraftType.displayCode,
            displayName: displayName,
            cruiseKtas: ktas,
            fuelFlowGph: max(roundedGph, 2.0),
            defaultCruiseAltitudeFt: altFt,
            defaultFlightRules: performance.defaultFlightRules == .ifr ? .ifr : .vfr,
            isDefault: isDefault
        )
    }
}
