import Foundation
import flightdeck_ffiFFI

/// One way to write a position.
public struct CoordinateOption: Decodable, Equatable, Identifiable, Sendable {
    /// Stable name of the format.
    public let format: String
    /// Name of the format for the pilot, such as `MGRS, 8-digit`.
    public let title: String
    public let value: String
    /// True for the format shown when no other is asked for.
    public let isDefault: Bool

    public var id: String { format }
}

/// The north a bearing is measured from.
public enum BearingReference: String, Codable, CaseIterable, Sendable {
    case magnetic
    case `true`
}

/// A place on the Earth, for turning bearings there from true to magnetic and back.
public struct MagneticPlace: Equatable, Sendable {
    public let latitudeDeg: Double
    public let longitudeDeg: Double

    public init(latitudeDeg: Double, longitudeDeg: Double) {
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
    }

    /// The result is from 0 up to 360 degrees.
    public func trueDeg(fromMagnetic degrees: Double) -> Double {
        FlightPlanRustBridge.trueBearingDeg(fromMagnetic: degrees, latDeg: latitudeDeg, lonDeg: longitudeDeg)
    }

    /// The result is from 0 up to 360 degrees.
    public func magneticDeg(fromTrue degrees: Double) -> Double {
        FlightPlanRustBridge.magneticBearingDeg(fromTrue: degrees, latDeg: latitudeDeg, lonDeg: longitudeDeg)
    }
}

/// How to cross a point on a bearing, and where the edit goes in the route.
public struct CrossPointEdit: Equatable, Sendable {
    /// Point to cross. Its `id` selects the visit when the route returns to the point.
    public var target: FlightPlanWaypoint
    public var inboundId: UUID
    public var bearingDeg: Double
    public var reference: BearingReference
    public var legLengthNm: Double
    public var isEarth: Bool
    /// True to fly to the inbound point from the present position now.
    public var isDirectTo: Bool
    public var ownshipPosition: FlightPlanWaypoint?
}

/// The leg that ends over a point on the bearing the pilot asked for.
public struct CrossBearingLeg: Codable, Equatable, Sendable {
    /// Identifier of the inbound point.
    public let ident: String
    public let name: String
    public let latitudeDeg: Double
    public let longitudeDeg: Double
    public let bearingTrueDeg: Double
    public let bearingMagneticDeg: Double?
    public let legLengthNm: Double
    /// The leg as `[latitude, longitude]` pairs.
    public let samples: [[Double]]
}

/// Leg lengths to offer for a crossing, in nautical miles.
public struct CrossBearingLegLengths: Decodable, Equatable, Sendable {
    public let presetsNm: [Double]
    public let minNm: Double
    public let maxNm: Double
}

/// Text that tells the pilot why an entry was refused.
public struct NavigationToolError: LocalizedError, Equatable, Sendable {
    public let message: String

    public var errorDescription: String? { message }
}

/// The moment the aircraft crossed a point that has a time on target.
public struct TimeOnTargetCrossing: Codable, Equatable, Sendable {
    public let waypointId: String
    public let ident: String
    public let totUtcS: Int64
    public let crossedUtcS: Double
}

/// Guidance to the next time on target, and the state of every timed point of the route.
public struct TimeOnTargetSolution: Decodable, Equatable, Sendable {
    public enum Phase: String, Decodable, Sendable {
        case planning, speedUp, slowDown, onSpeed, fixCrossed, missed
    }

    /// What to show, already worded.
    public struct Words: Decodable, Equatable, Sendable {
        public let speedTitle: String
        public let speedValue: String
        public let timeTitle: String
        public let timeValue: String
        public let target: String
        public let spoken: String
    }

    public struct Guidance: Decodable, Equatable, Sendable {
        public let phase: Phase
        public let waypointId: String
        public let ident: String
        public let totUtcS: Int64
        public let isUnable: Bool
        /// False once the time has been missed for so long that it no longer matters in flight.
        public let wantsAttention: Bool
        public let words: Words
    }

    public struct Point: Decodable, Equatable, Sendable {
        public let waypointId: String
        public let clock: String
        /// How early or late the point is expected, when that can be predicted.
        public let deviation: String?
    }

    public let guidance: Guidance?
    public let points: [Point]

    public static let none = TimeOnTargetSolution(guidance: nil, points: [])

    public func point(for id: UUID) -> Point? {
        points.first { $0.waypointId == id.uuidString }
    }
}

/// A point, a leg to it, and where on the screen they go.
struct LegFraming: Encodable {
    let latitudeDeg: Double
    let longitudeDeg: Double
    let legLengthNm: Double
    let legLengthPoints: Double
    let rightPoints: Double
    let downPoints: Double
    let mapBearingDeg: Double
    let bodyRadiusM: Double
}

/// Where a flat map looks.
public struct MapViewpoint: Codable, Equatable, Sendable {
    public let latitudeDeg: Double
    public let longitudeDeg: Double
    public let zoom: Double

    public init(latitudeDeg: Double, longitudeDeg: Double, zoom: Double) {
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
        self.zoom = zoom
    }
}

/// Where the map looks, and how it is turned and leans.
public struct MapPose: Codable, Equatable, Sendable {
    public let latitudeDeg: Double
    public let longitudeDeg: Double
    public let zoom: Double
    /// True bearing that points up on the screen.
    public let bearingDeg: Double
    /// Lean away from looking straight down.
    public let pitchDeg: Double

    public init(latitudeDeg: Double, longitudeDeg: Double, zoom: Double, bearingDeg: Double, pitchDeg: Double) {
        self.latitudeDeg = latitudeDeg
        self.longitudeDeg = longitudeDeg
        self.zoom = zoom
        self.bearingDeg = bearingDeg
        self.pitchDeg = pitchDeg
    }
}

extension FlightPlanRustBridge {
    // MARK: - Coordinates and bearings

    /// Every format of a position, or an empty list when it is not on the globe.
    public static func coordinateOptions(latDeg: Double, lonDeg: Double, isEarth: Bool) -> [CoordinateOption] {
        let data = takeBuffer(flightdeck_format_coordinate_options_json(latDeg, lonDeg, isEarth))
        return (try? decoder.decode([CoordinateOption].self, from: data)) ?? []
    }

    struct TypedCoordinate: Decodable {
        let latitudeDeg: Double
        let longitudeDeg: Double
        let ident: String
        /// Whether a route can hold `ident`, which is the text as typed.
        let isRouteText: Bool
    }

    /// Reads a position a pilot typed.
    static func parseCoordinate(_ text: String, isEarth: Bool) -> TypedCoordinate? {
        let data = text.withCString { takeBuffer(flightdeck_parse_coordinate_json($0, isEarth)) }
        return try? decoder.decode(TypedCoordinate.self, from: data)
    }

    /// Sun events on the solar day that contains `date`, on the Earth.
    public static func daylight(latDeg: Double, lonDeg: Double, at date: Date = .now) -> Daylight? {
        let data = takeBuffer(flightdeck_daylight_json(latDeg, lonDeg, Int64(date.timeIntervalSince1970)))
        return try? decoder.decode(Daylight.self, from: data)
    }

    /// The map view that shows a leg where asked, or nil when it cannot be shown.
    static func mapView(for framing: LegFraming) -> MapViewpoint? {
        let view: Result<MapViewpoint, NavigationToolError> = call(framing, flightdeck_frame_leg_json)
        return try? view.get()
    }

    /// A position as an ICAO route writes it, in whole minutes, such as `4041N07410W`.
    public static func icaoCoordinate(latDeg: Double, lonDeg: Double) -> String {
        text(flightdeck_format_icao_coordinate(latDeg, lonDeg))
    }

    /// Converts a magnetic bearing at a place on the Earth to a true one.
    static func trueBearingDeg(fromMagnetic magneticDeg: Double, latDeg: Double, lonDeg: Double) -> Double {
        flightdeck_magnetic_to_true_deg(magneticDeg, latDeg, lonDeg)
    }

    /// Converts a true bearing at a place on the Earth to a magnetic one.
    static func magneticBearingDeg(fromTrue trueDeg: Double, latDeg: Double, lonDeg: Double) -> Double {
        flightdeck_true_to_magnetic_deg(trueDeg, latDeg, lonDeg)
    }

    // MARK: - Crossing a point on a bearing

    public static let crossBearingLegLengths: CrossBearingLegLengths = {
        let data = takeBuffer(flightdeck_cross_bearing_leg_lengths_json())
        return (try? decoder.decode(CrossBearingLegLengths.self, from: data))
            ?? CrossBearingLegLengths(presetsNm: [], minNm: 0, maxNm: 0)
    }()

    private struct WireCrossBearingRequest: Encodable {
        let ident: String
        let latitudeDeg: Double
        let longitudeDeg: Double
        let bearingDeg: Double
        let reference: BearingReference
        let legLengthNm: Double
        let isEarth: Bool
        let bodyRadiusMeters: Double
    }

    /// The inbound leg of `edit` for a preview, or the reason there is none.
    public static func crossBearingLeg(
        for edit: CrossPointEdit,
        bodyRadiusMeters: Double
    ) -> Result<CrossBearingLeg, NavigationToolError> {
        let request = WireCrossBearingRequest(
            ident: edit.target.ident,
            latitudeDeg: edit.target.latitudeDeg,
            longitudeDeg: edit.target.longitudeDeg,
            bearingDeg: edit.bearingDeg,
            reference: edit.reference,
            legLengthNm: edit.legLengthNm,
            isEarth: edit.isEarth,
            bodyRadiusMeters: bodyRadiusMeters
        )
        return call(request, flightdeck_cross_bearing_leg_json)
    }

    struct WireCrossPointEdit: Encodable {
        let target: WireWaypoint
        let inboundId: String
        let bearingDeg: Double
        let reference: BearingReference
        let legLengthNm: Double
        let isEarth: Bool
        let directTo: Bool
        let ownshipPosition: WireWaypoint?

        init(_ edit: CrossPointEdit) {
            target = WireWaypoint(edit.target)
            inboundId = edit.inboundId.uuidString
            bearingDeg = edit.bearingDeg
            reference = edit.reference
            legLengthNm = edit.legLengthNm
            isEarth = edit.isEarth
            directTo = edit.isDirectTo
            ownshipPosition = edit.ownshipPosition.map(WireWaypoint.init)
        }
    }

    // MARK: - Time on target

    private struct WireTotPoint: Encodable {
        let id: String
        let ident: String
        let latitudeDeg: Double
        let longitudeDeg: Double
        let totUtcS: Int64?
    }

    private struct WireTotOwnship: Encodable {
        let latitudeDeg: Double
        let longitudeDeg: Double
        let groundSpeedKt: Double?
    }

    private struct WireTotInput: Encodable {
        let route: [WireTotPoint]
        let activeIndex: Int
        let ownship: WireTotOwnship?
        let nowUtcS: Double
        let crossing: TimeOnTargetCrossing?
        let bodyRadiusMeters: Double
        let displayUtcOffsetS: Int
    }

    /// Solves the guidance to the next time on target. Clock times in the result are Zulu.
    static func solveTimeOnTarget(
        waypoints: [FlightPlanWaypoint],
        activeIndex: Int,
        ownship: OwnshipSnapshot?,
        nowUtcS: Double,
        crossing: TimeOnTargetCrossing?,
        bodyRadiusMeters: Double
    ) -> TimeOnTargetSolution {
        var position: WireTotOwnship?
        if let lat = ownship?.latitudeDeg, let lon = ownship?.longitudeDeg, lat.isFinite, lon.isFinite {
            let speed = ownship?.groundSpeedKt
            position = WireTotOwnship(
                latitudeDeg: lat,
                longitudeDeg: lon,
                groundSpeedKt: speed?.isFinite == true ? speed : nil
            )
        }
        let input = WireTotInput(
            route: waypoints.map {
                WireTotPoint(
                    id: $0.id.uuidString,
                    ident: $0.ident,
                    latitudeDeg: $0.latitudeDeg,
                    longitudeDeg: $0.longitudeDeg,
                    totUtcS: $0.totUtcS
                )
            },
            activeIndex: max(activeIndex, 0),
            ownship: position,
            nowUtcS: nowUtcS,
            crossing: crossing,
            bodyRadiusMeters: bodyRadiusMeters,
            displayUtcOffsetS: 0
        )
        return (try? call(input, flightdeck_solve_tot_json).get()) ?? .none
    }

    private struct ParsedTime: Decodable {
        let totUtcS: Int64
    }

    /// Reads a time of day as the first such time at or after `notBeforeUtcS`.
    public static func parseTimeOnTarget(
        _ entry: String,
        utcOffsetS: Int,
        notBeforeUtcS: Int64
    ) -> Result<Int64, NavigationToolError> {
        let data = entry.withCString { raw in
            takeBuffer(flightdeck_parse_tot_entry_json(raw, Int32(clamping: utcOffsetS), notBeforeUtcS))
        }
        return (decodeReply(data) as Result<ParsedTime, NavigationToolError>).map(\.totUtcS)
    }

    /// A time of day as `HH:MM:SS`, with `Z` when `utcOffsetS` is zero.
    public static func clock(utcS: Int64, utcOffsetS: Int = 0) -> String {
        text(flightdeck_format_clock(utcS, Int32(clamping: utcOffsetS)))
    }

    // MARK: - What a saved plan keeps beside its route text

    static func extractWaypointOverrides(from waypoints: [FlightPlanWaypoint]) -> [WaypointNavOverride] {
        (try? call(waypoints.map(WireWaypoint.init), flightdeck_waypoint_overrides_extract_json).get()) ?? []
    }

    static func applyWaypointOverrides(
        _ overrides: [WaypointNavOverride],
        onto waypoints: [FlightPlanWaypoint]
    ) -> [FlightPlanWaypoint] {
        guard let saved = encodeUtf8(overrides), let route = encodeUtf8(waypoints.map(WireWaypoint.init)) else {
            return waypoints
        }
        let data = saved.withCString { savedPtr in
            route.withCString { routePtr in
                takeBuffer(flightdeck_waypoint_overrides_apply_json(savedPtr, routePtr))
            }
        }
        let restored = try? decoder.decode([WireWaypoint].self, from: data)
        return restored?.map { $0.toSwift() } ?? waypoints
    }

    // MARK: - Leg sequencing

    enum SequencingAction: UInt8 {
        case hold, advance, suspend
    }

    /// Decides whether the aircraft has passed the active point. Runs for every position fix, so it
    /// passes a struct instead of JSON.
    static func decideSequencing(
        ownship: OwnshipSnapshot,
        legStart: FlightPlanWaypoint?,
        active: FlightPlanWaypoint,
        next: FlightPlanWaypoint?,
        isSuspended: Bool,
        bodyRadiusMeters: Double
    ) -> (action: SequencingAction, crossedAgoS: Double?) {
        let decision = active.procedureRoleTag.withCString { roleTag in
            flightdeck_decide_sequencing(
                FlightDeckSequencingInput(
                    ownship: optionalPoint(ownship.latitudeDeg, ownship.longitudeDeg),
                    leg_start: optionalPoint(legStart?.latitudeDeg, legStart?.longitudeDeg),
                    active: optionalPoint(active.latitudeDeg, active.longitudeDeg),
                    next: optionalPoint(next?.latitudeDeg, next?.longitudeDeg),
                    ground_speed_kt: ownship.groundSpeedKt ?? 0,
                    body_radius_meters: bodyRadiusMeters,
                    role_tag_utf8: roleTag,
                    is_fly_over: active.turnType == .flyOver,
                    has_time_on_target: active.totUtcS != nil,
                    active_is_missed_approach: active.isMissedApproach,
                    next_is_missed_approach: next?.isMissedApproach ?? false,
                    is_suspended: isSuspended
                )
            )
        }
        return (
            SequencingAction(rawValue: decision.action) ?? .hold,
            decision.is_crossed ? decision.crossed_ago_s : nil
        )
    }

    private static func optionalPoint(_ latDeg: Double?, _ lonDeg: Double?) -> FlightDeckOptionalPoint {
        guard let latDeg, let lonDeg else { return FlightDeckOptionalPoint() }
        return FlightDeckOptionalPoint(is_set: true, latitude_deg: latDeg, longitude_deg: lonDeg)
    }

    // MARK: - Calls

    private struct ErrorReply: Decodable {
        struct Body: Decodable {
            let message: String
        }

        let error: Body
    }

    static func call<Input: Encodable, Output: Decodable>(
        _ input: Input,
        _ function: (UnsafePointer<CChar>?) -> FlightDeckByteBuffer
    ) -> Result<Output, NavigationToolError> {
        guard let json = encodeUtf8(input) else {
            return .failure(NavigationToolError(message: "Enter a number."))
        }
        return decodeReply(json.withCString { takeBuffer(function($0)) })
    }

    private static func decodeReply<Output: Decodable>(_ data: Data) -> Result<Output, NavigationToolError> {
        if let value = try? decoder.decode(Output.self, from: data) {
            return .success(value)
        }
        let reply = try? decoder.decode(ErrorReply.self, from: data)
        return .failure(NavigationToolError(message: reply?.error.message ?? "Unable to calculate this."))
    }

    static func text(_ buffer: FlightDeckByteBuffer) -> String {
        String(decoding: takeBuffer(buffer), as: UTF8.self)
    }
}
