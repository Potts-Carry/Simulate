import FlightDeckKit

/// Name of an airport, so that a wrong code is noticed.
enum PadFilingPlaceName {
    @MainActor
    static func of(_ place: AerodromeLocation?, controller: FlightDeckController) -> String? {
        guard case let .airportIdentifier(code)? = place else { return nil }
        return controller.lookupAirport(code)?.name
    }
}
