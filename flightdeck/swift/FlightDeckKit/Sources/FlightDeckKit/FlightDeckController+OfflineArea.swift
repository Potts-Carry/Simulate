import Foundation

extension FlightDeckController {
    /// How long the data of a flight stays after it, in seconds.
    static let flightAreaTail: TimeInterval = 2 * 86_400

    /// The corridor of the active plan with its alternates, or `nil` while it has no two places.
    /// It ends two days after the flight. Without a planned time, or with one that is long over, it
    /// stays until it is removed.
    public var plannedFlightArea: OfflineArea? {
        guard let request = planRequests[.active], let first = request.fixes.first, let last = request.fixes.last else {
            return nil
        }
        let alternates = [PlanSlotId.alternate1, .alternate2].compactMap { slot in
            waypoints(for: slot).last.map { [$0.latitudeDeg, $0.longitudeDeg] }
        }
        let arrival = request.departureUnix.map { max($0, planning.evaluations[.active]?.log.arrivalUnix ?? $0) }
        let end = arrival.map { Date(timeIntervalSince1970: TimeInterval($0) + Self.flightAreaTail) }
        return OfflineArea(
            id: "route/" + request.fixes.map(\.ident).joined(separator: " "),
            title: "\(first.ident) → \(last.ident)",
            place: .route(
                places: request.fixes.map(\.place), airports: [first.place, last.place] + alternates
            ),
            until: end.flatMap { $0 > dataPackStore.realClock() ? $0 : nil }
        )
    }

    /// The surroundings of the present position, or `nil` without one.
    public var surroundingsArea: OfflineArea? {
        guard primaryBody == .earth, let here = presentPositionWaypoint() else { return nil }
        return .surroundings(
            latitudeDeg: here.latitudeDeg, longitudeDeg: here.longitudeDeg,
            airport: nearestAirportIdent(nearLatitudeDeg: here.latitudeDeg, longitudeDeg: here.longitudeDeg)
        )
    }
}

extension OfflineArea {
    /// How far the surroundings of a place reach, nautical miles.
    public static let surroundingsNm = 100.0

    /// The surroundings of a place, named after the airport nearest to it.
    static func surroundings(latitudeDeg: Double, longitudeDeg: Double, airport: String?) -> OfflineArea {
        // To a hundredth of a degree, half a mile, so that standing still does not make another area.
        let centre = [latitudeDeg, longitudeDeg].map { ($0 * 100).rounded() / 100 }
        let name = airport ?? centre.map { $0.formatted(.number.precision(.fractionLength(2))) }.joined(separator: ", ")
        return OfflineArea(
            id: "around/\(name)", title: "Around \(name)",
            place: .around(centre: centre, radiusNm: surroundingsNm)
        )
    }
}

private extension PlanFix {
    var place: [Double] { [latitudeDeg, longitudeDeg] }
}
