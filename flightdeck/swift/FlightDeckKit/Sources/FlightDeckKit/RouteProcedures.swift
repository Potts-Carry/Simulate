import flightdeck_ffiFFI

/// A route along the departure or the arrival that a word of its text names.
struct RouteProcedure: Decodable {
    let waypoints: [FlightPlanRustBridge.WireWaypoint]
    /// The procedure as a pilot names it, such as `STAR JAIKE4`.
    let title: String
    /// How many of the next words the procedure has used up. The last of them is the last point here.
    let wordsUsed: Int
    /// Badge of the next point when radar vectors lead there from the departure.
    let nextPointTag: String?
}

extension CifpProcedureDatabase {
    private struct RouteProcedureRequest: Encodable {
        let waypoints: [FlightPlanRustBridge.WireWaypoint]
        let word: String
        let nextWords: [String]
        let departure: String?
        let destination: String?
    }

    /// Follows the departure or the arrival that `word` names, or returns nil when it names neither
    /// at the airports of this flight.
    func followRouteProcedure(
        _ word: String,
        after waypoints: [FlightPlanWaypoint],
        nextWords: [String],
        departure: String?,
        destination: String?
    ) -> RouteProcedure? {
        let request = RouteProcedureRequest(
            waypoints: waypoints.map(FlightPlanRustBridge.WireWaypoint.init),
            word: word,
            nextWords: nextWords,
            departure: departure,
            destination: destination
        )
        guard let handle, let json = FlightPlanRustBridge.encodeUtf8(request) else { return nil }
        let data = json.withCString {
            FlightPlanRustBridge.takeBuffer(flightdeck_cifp_follow_route_procedure_json(handle.raw, $0))
        }
        return try? FlightPlanRustBridge.decoder.decode(RouteProcedure.self, from: data)
    }
}
