import Foundation
import flightdeck_ffiFFI

/// Route text, and the route it goes into.
public enum RouteText: Sendable {
    /// Words that a pilot typed into `route` before its point at `place`, or at its end.
    case typed([String], into: [FlightPlanWaypoint] = [], at: Int? = nil, departure: String? = nil)
    /// A point that a pilot picked from a list, with the words typed before it that may lead to it.
    case picked(FlightPlanWaypoint, after: [String], into: [FlightPlanWaypoint], at: Int)
    /// The fields of a flight plan that hold its route.
    case flightPlan(departure: String?, route: String, destination: String?)
    /// A route in one piece, with its aerodromes at the ends if it has them.
    case pasted([String])
    /// A whole route that a pilot types, with its aerodromes at the ends if it has them.
    case whole([String])
    /// The points that a file lists.
    case listed([ExchangeWaypointDto])
}

/// What route text says.
public struct RouteReading: Sendable {
    /// The whole route.
    public var waypoints: [FlightPlanWaypoint] = []
    /// Parts of a text of its own that no point stands for, in their place.
    public var unread = UnreadRouteText()
    /// Words that the pilot has to look at.
    public var unresolved: [String] = []
    /// Which airways and procedures were followed, if any were.
    public var note: String?
    /// Which points of the followed procedures have no position and so are not in the route, in words.
    public var missingPointsNote: String?
}

/// The parts of a route text that no point stands for. They stay in the text until the pilot takes
/// them out.
public struct UnreadRouteText: Codable, Equatable, Sendable {
    /// One word of the route.
    public struct Word: Codable, Equatable, Sendable {
        public var text: String
        /// The point it stands after, or nil before the first point.
        public var after: UUID?
    }

    /// Which part to take out.
    public struct Part: Codable, Hashable, Sendable {
        let part: String
        let index: Int?
    }

    /// A part that the pilot has to look at.
    public struct Unresolved: Decodable, Equatable, Identifiable, Sendable {
        public let text: String
        public let part: Part

        public var id: Part { part }
    }

    public var departure: String?
    public var words: [Word] = []
    public var destination: String?

    /// A text in which every part has a point.
    public init() {}

    /// The parts that the pilot has to look at, in the order of the route.
    public var unresolved: [Unresolved] {
        guard self != UnreadRouteText(), let json = FlightPlanRustBridge.encodeUtf8(self) else { return [] }
        let data = json.withCString {
            FlightPlanRustBridge.takeBuffer(flightdeck_unresolved_route_parts_json($0))
        }
        return (try? FlightPlanRustBridge.decoder.decode([Unresolved].self, from: data)) ?? []
    }

    /// The point of `route` that `part` stands after.
    public func point(before part: Part, in route: [FlightPlanWaypoint]) -> FlightPlanWaypoint? {
        guard let index = part.index, words.indices.contains(index) else { return nil }
        return route.first { $0.id == words[index].after }
    }
}

extension FlightDeckController {
    /// Reads route text into the points of a route.
    public func readRoute(_ text: RouteText) -> RouteReading {
        syncNavdataPackToRust()
        let near = flightPlanWaypoints.last.map { [$0.latitudeDeg, $0.longitudeDeg] }
            ?? latestFrame.flatMap { frame in
                guard let latitude = frame.ownship.latitudeDeg, let longitude = frame.ownship.longitudeDeg else {
                    return nil
                }
                return [latitude, longitude]
            }
        let request = RouteReadRequest(
            text: text,
            pointIds: UUID(),
            userPoints: UserWaypointStore.shared.waypoints(for: primaryBody).map(RouteReadRequest.UserPoint.init),
            near: near,
            canUseNavdata: isEarthNavdataUsable,
            nowUtcS: (dataPackStore.referenceUtcOverride ?? Date()).timeIntervalSince1970
        )
        guard let json = FlightPlanRustBridge.encodeUtf8(request) else { return RouteReading() }
        let procedures = activeCifpDatabase?.handle
        let data = sessionHandle.withSession { session in
            json.withCString {
                FlightPlanRustBridge.takeBuffer(flightdeck_read_route_json(session, procedures?.raw, $0))
            }
        }
        guard let data, let read = try? FlightPlanRustBridge.decoder.decode(WireReading.self, from: data) else {
            return RouteReading()
        }
        let reading = RouteReading(
            waypoints: read.waypoints.map { $0.toSwift() },
            unread: read.unread,
            unresolved: read.unresolved,
            note: read.note,
            missingPointsNote: read.missingPointsNote
        )
        rememberAltitudes(in: reading, readFrom: text)
        return reading
    }

    /// Keeps the altitudes that a pilot wrote after `@`. A panel that sends the route back leaves them out.
    private func rememberAltitudes(in reading: RouteReading, readFrom text: RouteText) {
        let (words, route): ([String], [FlightPlanWaypoint]) = switch text {
        case let .typed(words, route, _, _): (words, route)
        case let .picked(_, words, route, _): (words, route)
        case let .pasted(words), let .whole(words): (words, [])
        case .flightPlan, .listed: ([], [])
        }
        guard words.contains(where: { $0.contains("@") }) else { return }
        let known = Set(route.map(\.id))
        for point in reading.waypoints where point.altitudeConstraint.isAssigned && !known.contains(point.id) {
            recordPanelWaypointMetadata(point)
        }
    }
}

private struct WireReading: Decodable {
    let waypoints: [FlightPlanRustBridge.WireWaypoint]
    let unread: UnreadRouteText
    let unresolved: [String]
    let note: String?
    let missingPointsNote: String?
}

private struct RouteReadRequest: Encodable {
    struct UserPoint: Encodable {
        let key, ident, name: String
        let latitudeDeg, longitudeDeg, altitudeDatumM: Double

        init(_ saved: SavedUserWaypoint) {
            let point = saved.asNavigationPoint
            key = point.key
            ident = point.identifier
            name = point.name
            latitudeDeg = point.latitudeDeg
            longitudeDeg = point.longitudeDeg
            altitudeDatumM = point.elevationDatumM
        }
    }

    let text: RouteText
    let pointIds: UUID
    let userPoints: [UserPoint]
    let near: [Double]?
    let canUseNavdata: Bool
    let nowUtcS: Double
}

extension RouteText: Encodable {
    private enum CodingKeys: String, CodingKey {
        case source, words, route, place, departure, point, points, destination
    }

    public func encode(to encoder: Encoder) throws {
        var fields = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .typed(words, route, place, departure):
            try fields.encode("typed", forKey: .source)
            try fields.encode(words, forKey: .words)
            try encode(route, at: place, into: &fields)
            try fields.encodeIfPresent(departure, forKey: .departure)
        case let .picked(point, words, route, place):
            try fields.encode("picked", forKey: .source)
            try fields.encode(FlightPlanRustBridge.WireWaypoint(point), forKey: .point)
            try fields.encode(words, forKey: .words)
            try encode(route, at: place, into: &fields)
        case let .flightPlan(departure, route, destination):
            try fields.encode("flightPlan", forKey: .source)
            try fields.encodeIfPresent(departure, forKey: .departure)
            try fields.encode(route, forKey: .route)
            try fields.encodeIfPresent(destination, forKey: .destination)
        case let .pasted(words):
            try fields.encode("pasted", forKey: .source)
            try fields.encode(words, forKey: .words)
        case let .whole(words):
            try fields.encode("whole", forKey: .source)
            try fields.encode(words, forKey: .words)
        case let .listed(points):
            try fields.encode("listed", forKey: .source)
            try fields.encode(points, forKey: .points)
        }
    }

    private func encode(
        _ route: [FlightPlanWaypoint], at place: Int?, into fields: inout KeyedEncodingContainer<CodingKeys>
    ) throws {
        try fields.encode(route.map(FlightPlanRustBridge.WireWaypoint.init), forKey: .route)
        try fields.encode(place ?? route.count, forKey: .place)
    }
}
