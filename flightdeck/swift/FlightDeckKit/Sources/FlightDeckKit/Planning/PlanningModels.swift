import Foundation

/// A route point handed to the planning core.
public struct PlanFix: Codable, Equatable, Sendable {
    public let ident: String
    public let latitudeDeg: Double
    public let longitudeDeg: Double

    public init(ident: String, latitudeDeg: Double, longitudeDeg: Double) {
        self.ident = ident
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
    }
}

/// Highest ground around one point of the route.
public struct PlanTerrainSample: Codable, Equatable, Sendable {
    public let distanceNm: Double
    /// Highest ground under the path.
    public let elevationFt: Double
    /// Highest ground anywhere in the corridor.
    public let corridorFt: Double

    public init(distanceNm: Double, elevationFt: Double, corridorFt: Double) {
        self.distanceNm = distanceNm
        self.elevationFt = elevationFt
        self.corridorFt = corridorFt
    }
}

/// A plan to evaluate, as `flightdeck_planning::desk::PlanInput` reads it.
public struct PlanInput: Codable, Equatable, Sendable {
    public enum Rules: String, Codable, Sendable { case vfr, ifr }

    public var fixes: [PlanFix]
    public var departureElevationFt: Double
    public var destinationElevationFt: Double
    public var cruiseAltitudeFt: Double
    public var ceilingFt: Double
    public var departureUnix: Int64
    public var nowUnix: Int64
    public var rules: Rules
    public var cruiseTasKt: Double
    public var cruiseBurnGph: Double
    public var fuelOnBoardGal: Double?
    public var alternate: PlanFix?
    /// Whole width, centred on the path.
    public var corridorWidthNm: Double
    public var terrain: [PlanTerrainSample]
}

/// A plan with everything known about it.
public struct PlanEvaluation: Decodable, Equatable, Sendable {
    public let log: NavLog
    public let altitudes: [AltitudeOption]
    public let departure: AirportOutlook
    public let destination: AirportOutlook
    public let alternate: AirportOutlook?
    public let arrivalDaylight: Daylight
    public let profile: PlanProfile
    public let advisoryCoverage: AdvisoryCoverage
    public let pilotReports: [NearbyPilotReport]
    public let findings: [PlanFinding]
}

/// Whether the advisories received say anything about the whole time of a flight.
public enum AdvisoryCoverage: String, Decodable, Sendable {
    case complete, noSigmets, missingGairmets, notIssuedYet
}

public struct NavLog: Decodable, Equatable, Sendable {
    public struct Wind: Decodable, Equatable, Sendable {
        public let fromTrueDeg: Double
        public let speedKt: Double
        public let headwindKt: Double
        public let temperatureC: Double
    }

    public struct Leg: Decodable, Equatable, Sendable {
        public let from: String
        public let to: String
        public let distanceNm: Double
        public let courseMagneticDeg: Double
        public let headingMagneticDeg: Double
        /// Altitude at the end of the leg.
        public let altitudeFt: Double
        public let trueAirspeedKt: Double
        public let groundspeedKt: Double
        public let wind: Wind?
        public let eteS: Double
        public let etaUnix: Int64
        public let fuelGal: Double
        public let fuelRemainingGal: Double?
    }

    public struct PhaseChange: Decodable, Equatable, Sendable {
        public let distanceNm: Double
        public let altitudeFt: Double
        public let atUnix: Int64
    }

    public struct Fuel: Decodable, Equatable, Sendable {
        public let taxiGal: Double
        public let tripGal: Double
        public let alternateGal: Double?
        public let reserveGal: Double
        public let reserveMin: Double
        /// Regulation the reserve comes from.
        public let reserveCitation: String
        public let requiredGal: Double
        public let onBoardGal: Double?
        public let landingGal: Double?
        public let landingEnduranceMin: Double?
        public let marginGal: Double?
    }

    public enum WindCoverage: String, Decodable, Sendable { case full, partial, none }

    public struct WindSource: Decodable, Equatable, Sendable {
        public let model: String
        public let cycleUnix: Int64
        public let firstValidUnix: Int64
        public let lastValidUnix: Int64
    }

    public let legs: [Leg]
    public let distanceNm: Double
    public let eteS: Double
    public let departureUnix: Int64
    public let arrivalUnix: Int64
    public let meanHeadwindKt: Double?
    public let topAltitudeFt: Double
    public let topOfClimb: PhaseChange
    public let topOfDescent: PhaseChange
    public let fuel: Fuel
    public let windCoverage: WindCoverage
    public let winds: WindSource?
    /// True when climb and descent use typical figures instead of the aircraft's own.
    public let climbDescentAssumed: Bool
}

/// The same flight at another cruising altitude.
public struct AltitudeOption: Decodable, Equatable, Sendable, Identifiable {
    public let altitudeFt: Double
    public let eteS: Double
    public let fuelGal: Double
    public let meanHeadwindKt: Double?
    public let temperatureC: Double?
    /// False when the route is too short to level off there.
    public let reached: Bool
    public var id: Double { altitudeFt }
}

public enum WeatherCategory: String, Decodable, Sendable, CaseIterable {
    case vfr, mvfr, ifr, lifr

    /// Name as printed on every weather product.
    public var label: String { rawValue.uppercased() }
}

public struct StationConditions: Decodable, Equatable, Sendable {
    public let windFromDeg: Double?
    public let windKt: Double?
    public let gustKt: Double?
    public let visibilitySm: Double?
    public let visibilityOrMore: Bool
    public let ceilingFt: Double?
    public let skyReported: Bool
    public let weather: String?
}

/// Weather at an airport at the time the flight is there.
public struct AirportOutlook: Decodable, Equatable, Sendable {
    public struct Observed: Decodable, Equatable, Sendable {
        public let station: String
        public let distanceNm: Double
        public let observedUnix: Int64
        public let category: WeatherCategory?
        public let raw: String
        public let conditions: StationConditions
        public let temperatureC: Double?
        public let dewpointC: Double?
        public let altimeterInHg: Double?
    }

    public struct Forecast: Decodable, Equatable, Sendable {
        public let station: String
        public let distanceNm: Double
        public let issuedUnix: Int64?
        public let raw: String
        /// When the conditions apply: the time the flight is there, or the start of the forecast if that is later.
        public let expectedAtUnix: Int64
        public let expected: Expected
    }

    public struct Expected: Decodable, Equatable, Sendable {
        public let prevailing: StationConditions
        public let category: WeatherCategory?
        public let variations: [Variation]
        public let worstCategory: WeatherCategory?
    }

    public struct Variation: Decodable, Equatable, Sendable {
        public enum Kind: String, Decodable, Sendable { case prevailing, becoming, temporary, probable }
        public let kind: Kind
        public let probabilityPct: Int?
        public let conditions: StationConditions
        public let category: WeatherCategory?
    }

    public let ident: String
    public let atUnix: Int64
    public let observed: Observed?
    public let forecast: Forecast?
    public let densityAltitudeFt: Double?
}

public struct Daylight: Decodable, Equatable, Sendable {
    public let civilDawnUnix: Int64?
    public let sunriseUnix: Int64?
    public let sunsetUnix: Int64?
    public let civilDuskUnix: Int64?
    public let isNight: Bool
}

/// Everything the vertical profile draws except terrain.
public struct PlanProfile: Decodable, Equatable, Sendable {
    public struct TrackPoint: Decodable, Equatable, Sendable {
        public enum Phase: String, Decodable, Sendable { case climb, cruise, descent }
        public let distanceNm: Double
        public let latitudeDeg: Double
        public let longitudeDeg: Double
        public let altitudeFt: Double
        public let courseTrueDeg: Double
        public let atUnix: Int64
        public let phase: Phase
    }

    public struct Air: Decodable, Equatable, Sendable {
        public let distanceNm: Double
        public let altitudeFt: Double
        public let fromTrueDeg: Double
        public let fromMagneticDeg: Double
        public let speedKt: Double
        public let headwindKt: Double
        public let temperatureC: Double
        public let relativeHumidityPct: Double?
    }

    public struct Point: Decodable, Equatable, Sendable {
        public let distanceNm: Double
        public let altitudeFt: Double
    }

    /// One closed shape seen from the side. Both edges run from the departure on.
    public struct Outline: Decodable, Equatable, Sendable {
        public let ceiling: [Point]
        public let floor: [Point]
    }

    /// The shape of an airspace or advisory, which never reaches below the ground.
    public struct Silhouette: Decodable, Equatable, Sendable {
        /// Where the path crosses its boundary.
        public let onPath: [Outline]
        /// Seen through the whole corridor. Empty when that shows nothing more.
        public let inCorridor: [Outline]
    }

    /// Where something lies that the path does not cross.
    public struct Abeam: Decodable, Equatable, Sendable {
        public enum Side: String, Decodable, Sendable { case left, right }
        public let side: Side
        public let distanceNm: Double
    }

    public struct TerrainClearance: Decodable, Equatable, Sendable {
        public let clearanceFt: Double
        public let elevationFt: Double
        public let distanceNm: Double
    }

    /// One airspace with all its sectors.
    public struct Airspace: Decodable, Equatable, Sendable, Identifiable {
        /// A sector with its own limits.
        public struct Shelf: Decodable, Equatable, Sendable {
            public let startNm: Double
            public let endNm: Double
            public let altitudeSummary: String
            /// A position inside, where ``FlightDeckController/airspacesAtPoint(latitudeDeg:longitudeDeg:)``
            /// finds the same sector.
            public let latitudeDeg: Double
            public let longitudeDeg: Double
            public let shape: [Outline]
        }

        /// The stretch the planned path is inside, also in altitude.
        public struct Entered: Decodable, Equatable, Sendable {
            public let startNm: Double
            public let endNm: Double
            public let altitudeFt: Double
        }

        public let airspaceKey: String
        public let name: String
        public let classCode: String
        public let localType: String
        public let hours: String
        public let agency: String
        public let startNm: Double
        public let endNm: Double
        /// `nil` when the path crosses its boundary.
        public let abeam: Abeam?
        public let entered: Entered?
        /// Feet between the path and the airspace it passes over (positive) or under (negative).
        public let passesByFt: Double?
        /// In the order they are met, on the path or where the airspace comes closest to it.
        public let shelves: [Shelf]
        public let shape: Silhouette
        public var id: String { "\(airspaceKey)|\(classCode)" }
    }

    public struct Hazard: Decodable, Equatable, Sendable, Identifiable {
        public enum Kind: String, Decodable, Sendable {
            case convection, icing, turbulence, instrumentConditions, mountainObscuration
            case lowLevelWindShear, strongSurfaceWind, volcanicAsh, other
        }

        public let name: String
        public let hazard: Kind
        public let isSigmet: Bool
        public let startNm: Double
        public let endNm: Double
        public let floorFt: Double
        public let ceilingFt: Double?
        /// Both limits in words, such as "surface to 2,000 ft AGL".
        public let limits: String
        /// True when the planned path passes through it, not only over or under it.
        public let onPath: Bool
        /// `nil` when the path crosses its boundary.
        public let abeam: Abeam?
        public let toUnix: Int64
        public let text: String?
        public let shape: Silhouette
        public var id: String { "\(name)|\(startNm)|\(floorFt)|\(toUnix)" }
    }

    public let topFt: Double
    public let track: [TrackPoint]
    public let air: [Air]
    public let freezingLevel: [Point]
    /// Where the path is lowest over the highest ground of the corridor, nil without terrain.
    public let leastClearance: TerrainClearance?
    /// False when no airspace data is installed. Then an empty `airspaces` says nothing.
    public let airspaceCharted: Bool
    /// In the order they are met.
    public let airspaces: [Airspace]
    public let hazards: [Hazard]
}

public struct NearbyPilotReport: Decodable, Equatable, Sendable, Identifiable {
    public struct Report: Decodable, Equatable, Sendable {
        public let observedUnix: Int64
        public let latitudeDeg: Double
        public let longitudeDeg: Double
        public let altitudeFt: Double?
        public let aircraft: String
        public let turbulence: String?
        public let icing: String?
        public let raw: String
    }

    public let report: Report
    public let offsetNm: Double
    public let alongNm: Double
    public var id: String { "\(report.observedUnix)|\(report.raw)" }
}

/// The airspace a route through one place has to reckon with.
public struct SpotAirspace: Decodable, Equatable, Sendable {
    public let name: String
    public let altitudeSummary: String
    public let severity: PlanFinding.Severity
}

/// One thing the pilot should know before going.
public struct PlanFinding: Decodable, Equatable, Sendable, Identifiable {
    public enum Severity: String, Decodable, Sendable, CaseIterable { case stop, caution, note, clear }
    public enum Subject: String, Decodable, Sendable {
        case fuel, departureWeather, destinationWeather, alternate, daylight, terrain, airspace
        case advisory, icing, winds, cruisingAltitude, densityAltitude
    }

    public let subject: Subject
    public let severity: Severity
    public let title: String
    public let detail: String
    public var id: String { "\(subject.rawValue)|\(title)" }
}

/// Weather a plan is evaluated against. Raw values are the names the FFI takes.
public enum PlanningProduct: String, Codable, Sendable, CaseIterable {
    case windsAloft, observations, forecasts, sigmets, gairmets, pilotReports

    public var label: String {
        switch self {
        case .windsAloft: "Winds aloft"
        case .observations: "METARs"
        case .forecasts: "TAFs"
        case .sigmets: "SIGMETs"
        case .gairmets: "G-AIRMETs"
        case .pilotReports: "Pilot reports"
        }
    }
}

/// Where weather requests go.
public enum WeatherOrigin: Codable, Equatable, Sendable {
    case government
    case relay(baseUrl: String)

    private enum CodingKeys: String, CodingKey { case kind, baseUrl }

    public init(from decoder: any Decoder) throws {
        let box = try decoder.container(keyedBy: CodingKeys.self)
        switch try box.decode(String.self, forKey: .kind) {
        case "relay": self = .relay(baseUrl: try box.decode(String.self, forKey: .baseUrl))
        case "government": self = .government
        case let kind:
            throw DecodingError.dataCorruptedError(forKey: .kind, in: box, debugDescription: "unknown origin \(kind)")
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var box = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .government: try box.encode("government", forKey: .kind)
        case let .relay(baseUrl):
            try box.encode("relay", forKey: .kind)
            try box.encode(baseUrl, forKey: .baseUrl)
        }
    }
}

public struct WeatherRequest: Codable, Equatable, Sendable {
    public let url: String
    public let source: String
    public let needsSession: Bool
}

public struct WeatherDownload: Codable, Equatable, Sendable {
    public let product: PlanningProduct
    public let attempts: [WeatherRequest]
}

public struct FlightWeatherQuery: Codable, Equatable, Sendable {
    public var origin: WeatherOrigin
    /// Latitude and longitude pairs of the whole route.
    public var points: [[Double]]
    /// Latitude and longitude pairs of the airports whose weather decides the flight.
    public var airports: [[Double]]
    public var departureUnix: Int64
    public var arrivalUnix: Int64
    public var nowUnix: Int64
}

/// Visible map and altitude for wind barbs.
public struct WindBarbQuery: Codable, Equatable, Sendable {
    public var west: Double
    public var south: Double
    public var east: Double
    public var north: Double
    public var altitudeFt: Double
    public var atUnix: Int64

    public init(west: Double, south: Double, east: Double, north: Double, altitudeFt: Double, atUnix: Int64) {
        self.west = west
        self.south = south
        self.east = east
        self.north = north
        self.altitudeFt = altitudeFt
        self.atUnix = atUnix
    }
}
