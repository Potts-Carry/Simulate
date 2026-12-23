import FlightDeckKit
import SwiftUI

/// Message shown directly under the route field or in the procedures card.
struct PadRouteNotice: Equatable {
    let status: PadStatus
    let text: String

    static func good(_ text: String) -> Self { Self(status: .good, text: text) }
    static func note(_ text: String) -> Self { Self(status: .note, text: text) }
    static func caution(_ text: String) -> Self { Self(status: .caution, text: text) }
}

/// Writes route values the way a pilot would say them.
enum PadRouteWords {
    static func points(_ count: Int) -> String {
        count == 1 ? "1 point" : "\(count) points"
    }

    static func distance(_ nauticalMiles: Double) -> String {
        "\(Int(nauticalMiles.rounded()).formatted(.number.locale(Locale(identifier: "en_US")))) NM"
    }

    /// Altitude limit for a chip, where the room is small. Empty without a limit.
    static func shortLimit(_ constraint: WaypointAltitudeConstraint) -> String {
        switch constraint {
        case .none: ""
        case .at(let feet): PadFormat.altitude(Double(feet))
        case .atOrAbove(let feet): "≥\(PadFormat.altitude(Double(feet)))"
        case .atOrBelow(let feet): "≤\(PadFormat.altitude(Double(feet)))"
        case .between(let low, let high):
            "\(PadFormat.altitude(Double(low)))–\(PadFormat.altitude(Double(high)))"
        }
    }

    /// Altitude limit in full words. Empty without a limit.
    static func limit(_ constraint: WaypointAltitudeConstraint) -> String {
        switch constraint {
        case .none: ""
        case .at(let feet): "At \(PadFormat.altitude(Double(feet)))"
        case .atOrAbove(let feet): "At or above \(PadFormat.altitude(Double(feet)))"
        case .atOrBelow(let feet): "At or below \(PadFormat.altitude(Double(feet)))"
        case .between(let low, let high):
            "\(PadFormat.altitude(Double(low))) to \(PadFormat.altitude(Double(high)))"
        }
    }

    /// Names the airways and procedures that the typed words stood for.
    ///
    /// The report has the form "Expanded V3 (4 fixes → MXE), SID PORTT4". For the routes that are not
    /// active it covers the whole route, so names that were not typed just then are left out.
    static func expanded(_ report: String, of typed: [String]) -> [String] {
        report.replacingOccurrences(of: "Expanded ", with: "").components(separatedBy: ", ").compactMap { part in
            let words = part.split(separator: " ")
            guard let first = words.first else { return nil }
            let role = ["SID": "departure ", "STAR": "arrival "][String(first)]
            let ident = role == nil ? first : (words.dropFirst().first ?? first)
            guard typed.contains(where: { $0.contains(ident) || ident.hasPrefix($0) }) else { return nil }
            return "\(role ?? "")\(ident)"
        }
    }

    /// Altitude and turn of a point in one line.
    static func altitudeAndTurn(_ waypoint: FlightPlanWaypoint) -> String {
        var parts = [limit(waypoint.altitudeConstraint)]
        if waypoint.turnType == .flyOver { parts.append("fly over") }
        switch waypoint.turnDirection {
        case .auto: break
        case .left: parts.append("turn left")
        case .right: parts.append("turn right")
        }
        let line = parts.filter { !$0.isEmpty }.joined(separator: ", ")
        guard let first = line.first else { return "None" }
        return first.uppercased() + line.dropFirst()
    }

    /// Roles of a point in a published procedure, such as "Final approach fix".
    static func roles(_ tag: String) -> String {
        tag.split(separator: "·")
            .map { part in
                switch part.trimmingCharacters(in: .whitespaces) {
                case "IAF": "Initial approach fix"
                case "FAF": "Final approach fix"
                case "MAPt": "Missed approach point"
                case "MISSED", "MA": "Missed approach"
                case "VTF": "Vectors to final"
                case let other: other
                }
            }
            .joined(separator: ", ")
    }

    static func coordinates(_ latitude: Double, _ longitude: Double) -> String {
        String(
            format: "%.4f° %@, %.4f° %@",
            abs(latitude), latitude < 0 ? "S" : "N", abs(longitude), longitude < 0 ? "W" : "E"
        )
    }

    /// Name of the point, without the leg codes that published procedures put there.
    static func name(of waypoint: FlightPlanWaypoint) -> String {
        if waypoint.pointKey.hasPrefix("cifp:") { return "" }
        return waypoint.name == waypoint.ident ? "" : waypoint.name
    }

    /// Why downloaded data cannot be used, as the end of a sentence about it.
    static func problem(_ validity: AeroPackValidity) -> String {
        func day(_ date: Date) -> String { PadFormat.zuluDay(Int64(date.timeIntervalSince1970)) }
        return switch validity {
        case .valid: "cannot be used here"
        case .expiredInvalid(let pack, _): "expired \(day(pack.effectiveUntilUtc))"
        case .notYetEffective(let pack, _): "cannot be used before \(day(pack.effectiveFromUtc))"
        case .notDownloaded: "missing from this iPad"
        }
    }

    static func slot(_ slot: PlanSlotId) -> String {
        switch slot {
        case .active: "Active"
        case .standby: "Standby"
        case .alternate1: "Alternate 1"
        case .alternate2: "Alternate 2"
        }
    }
}

extension WaypointKind {
    /// Line symbol close to the one charts print for this kind of point.
    var routeSymbol: String {
        switch self {
        case .airport: "airplane"
        case .vortac, .vorDme, .vor, .tacan: "hexagon"
        case .ndb: "circle.dotted"
        case .fix: "triangle"
        case .vfrWaypoint: "flag"
        case .coordinate: "mappin"
        case .planetarySite: "globe"
        }
    }

    /// Kind of point in sentence case.
    var routeTitle: String {
        switch self {
        case .airport: "Airport"
        case .vortac: "VORTAC"
        case .vorDme: "VOR/DME"
        case .vor: "VOR"
        case .tacan: "TACAN"
        case .ndb: "NDB"
        case .fix: "Fix"
        case .vfrWaypoint: "VFR waypoint"
        case .coordinate: "Coordinates"
        case .planetarySite: "Landmark"
        }
    }
}

extension FlightPlanWaypoint {
    /// The same place as an entry of the navigation database.
    var routeNavigationPoint: NavigationPoint {
        NavigationPoint(
            key: pointKey,
            identifier: ident,
            kind: kind,
            name: name,
            region: region,
            latitudeDeg: latitudeDeg,
            longitudeDeg: longitudeDeg,
            elevationDatumM: altitudeDatumM,
            runways: runways
        )
    }
}
