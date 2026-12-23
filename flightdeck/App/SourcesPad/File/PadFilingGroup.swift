import FlightDeckKit

/// Groups of the filing form, in the order a pilot thinks of them.
enum PadFilingGroup: CaseIterable {
    case status, clearance, flight, departure, route, destination, fuel, other, rescue, pilot, standby

    /// Rows in reading order, which is the order in which problems are visited. Entries of Item 18
    /// stand where they appear when another value makes them necessary.
    private static let readingOrder: [PadFilingPlace] = [
        .signIn, .field(.landingPlace),
        .rules, .flightType, .field(.aircraftId), .field(.entry(.reg)), .field(.aircraftType),
        .field(.entry(.typ)), .aircraftCount, .wake, .equipment,
        .field(.departure), .field(.entry(.dep)), .departureTime,
        .field(.route), .field(.speed), .field(.level),
        .field(.destination), .field(.entry(.dest)), .field(.totalEet), .field(.alternate1),
        .field(.entry(.altn)), .field(.alternate1Route), .field(.alternate2), .field(.alternate2Route),
        .field(.fuelEndurance), .field(.personsOnBoard),
        .field(.aircraftColor), .survival, .field(.supplementalRemarks),
        .field(.pilotName), .field(.pilotPhone), .field(.pilotHomeBase), .field(.pilotHomeBasePhone),
        .field(.standbyDeparture), .field(.standbyRoute), .field(.standbySpeed), .field(.standbyLevel),
        .field(.standbyDestination), .field(.standbyTotalEet),
    ] + PadFilingIndicator.allCases.map { .field(.entry($0)) }

    /// The first of `places` on the screen.
    static func first(of places: some Collection<PadFilingPlace>, in state: FlightPlanFormState) -> PadFilingPlace? {
        for group in allCases {
            let shown = places.filter { $0.group(in: state) == group }
            if shown.contains(.head(group)) { return .head(group) }
            if let place = readingOrder.first(where: shown.contains) { return place }
        }
        return places.first
    }
}
