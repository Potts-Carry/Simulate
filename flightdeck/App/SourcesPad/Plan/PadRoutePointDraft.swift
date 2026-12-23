import FlightDeckKit

/// Changes to a point of the route that are not saved yet.
struct PadRoutePointDraft: Equatable {
    enum Limit: Hashable {
        case none, at, atOrAbove, atOrBelow, between
    }

    var limit: Limit
    /// The only altitude, or the lower of two.
    var lowFeet: Int { didSet { if highFeet < lowFeet { highFeet = lowFeet } } }
    var highFeet: Int { didSet { if lowFeet > highFeet { lowFeet = highFeet } } }
    var turnType: WaypointTurnType
    var turnDirection: WaypointTurnDirection
    var ident: String
    var kind: WaypointKind
    var totUtcS: Int64?

    init(_ waypoint: FlightPlanWaypoint, cruiseFeet: Int) {
        turnType = waypoint.turnType
        turnDirection = waypoint.turnDirection
        ident = waypoint.ident
        kind = waypoint.kind
        totUtcS = waypoint.totUtcS
        lowFeet = waypoint.altitudeConstraint.primaryFeet ?? max(cruiseFeet, 1_500)
        highFeet = lowFeet + 2_000
        switch waypoint.altitudeConstraint {
        case .none: limit = .none
        case .at: limit = .at
        case .atOrAbove: limit = .atOrAbove
        case .atOrBelow: limit = .atOrBelow
        case .between(_, let high):
            limit = .between
            highFeet = max(high, lowFeet)
        }
    }

    /// Whether the route takes the typed identifier. It ignores one with other characters without a word.
    var hasUsableIdent: Bool {
        let typed = ident.trimmingCharacters(in: .whitespaces)
        return (1...24).contains(typed.count) && typed.allSatisfy {
            $0.isASCII && ($0.isLetter || $0.isNumber || " /-.'".contains($0))
        }
    }

    var constraint: WaypointAltitudeConstraint {
        switch limit {
        case .none: .none
        case .at: .at(feet: lowFeet)
        case .atOrAbove: .atOrAbove(feet: lowFeet)
        case .atOrBelow: .atOrBelow(feet: lowFeet)
        case .between: .between(lowerFeet: lowFeet, upperFeet: highFeet)
        }
    }
}
