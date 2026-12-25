import Foundation

// Twins of `icao_fpl::viewmodel::dc_frz` and `icao_fpl::plan::dc_frz_call`. All words, addresses and
// decisions come from Rust.

/// What the pilot has told Washington Center about a plan that enters the DC FRZ.
public struct DcFrzCall: Codable, Sendable, Equatable {
    public var message: String
    public var preparedAtUnix: Int64?
    public var confirmedAtUnix: Int64?

    enum CodingKeys: String, CodingKey {
        case message
        case preparedAtUnix = "prepared_at_unix"
        case confirmedAtUnix = "confirmed_at_unix"
    }
}

/// Filing by phone, for a plan that Flight Service does not take because of the DC FRZ.
public struct DcFrzFilingView: Codable, Sendable, Equatable {
    public struct Headline: Codable, Sendable, Equatable {
        public var title: String
        public var detail: String
    }

    public struct Link: Codable, Sendable, Equatable {
        public var label: String
        public var url: String
    }

    public struct Phone: Codable, Sendable, Equatable {
        public var label: String
        public var number: String
        public var url: String
    }

    public struct Mail: Codable, Sendable, Equatable {
        public var to: String
        public var subject: String
        public var body: String
        public var url: String
        public var note: String
        /// What is still missing in the message.
        public var blockedReason: String?
    }

    public enum Step: String, Codable, Sendable {
        case notStarted, prepared, confirmed, changed
    }

    public struct Unit: Codable, Sendable, Equatable {
        public var call: Phone
        public var mail: Mail
        public var clearance: Phone
        public var checklist: [String]
        public var step: Step
        public var stepText: String?
        public var stepAtUnix: Int64?
    }

    public var title: String
    public var detail: String
    /// Nil when Washington Center does not take the flight either.
    public var unit: Unit?
    public var notice: Link
    /// Replaces "Not filed" once the pilot has given the plan by phone.
    public var headline: Headline?
}

/// Points of the active route of a plan, and the plan fields that they were resolved from.
public struct FplRouteGeometry: Encodable, Sendable, Equatable {
    public struct Point: Encodable, Sendable, Equatable {
        var ident: String
        var latDeg: Double
        var lonDeg: Double
        var isMissedApproach: Bool

        init(_ waypoint: FlightPlanWaypoint) {
            ident = waypoint.ident
            latDeg = waypoint.latitudeDeg
            lonDeg = waypoint.longitudeDeg
            isMissedApproach = waypoint.isMissedApproach
        }
    }

    var departure: String?
    var routeRaw: String
    var destination: String?
    var points: [Point]
    var alternates: [Point]
    var unresolved: [String]
}

extension FlightDeckController {
    /// The points of `record`, looked up now, for Rust to measure them against the DC FRZ.
    public func routeGeometry(of record: FlightPlanRecord) -> FplRouteGeometry {
        let route = compileSlot(.active, from: record)
        let alternates = [PlanSlotId.alternate1, .alternate2].compactMap {
            compileSlot($0, from: record)?.waypoints.last
        }
        return FplRouteGeometry(
            departure: record.plan.departure?.icaoString,
            routeRaw: record.plan.routeRaw,
            destination: record.plan.destination?.icaoString,
            points: route?.waypoints.map(FplRouteGeometry.Point.init) ?? [],
            alternates: alternates.map(FplRouteGeometry.Point.init),
            unresolved: route?.unresolvedTokens ?? []
        )
    }

    /// The filing form of `record`, with its route measured.
    public func planForm(
        of record: FlightPlanRecord, nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanFormState {
        try FplBridge.planFormInit(
            record: record, authGate: authSessionGate, geometry: routeGeometry(of: record), nowUnix: nowUnix
        )
    }

    /// The form after `action`. The action may change the route, so it is measured again.
    public func planForm(
        _ state: FlightPlanFormState, after action: FlightPlanFormAction,
        nowUnix: Int64 = Int64(Date().timeIntervalSince1970)
    ) throws -> FlightPlanFormState {
        let reduced = try FplBridge.planFormReduce(state, action: action, nowUnix: nowUnix)
        return try FplBridge.planFormInit(
            record: reduced.record, authGate: reduced.authGate,
            geometry: routeGeometry(of: reduced.record), nowUnix: nowUnix
        )
    }
}
