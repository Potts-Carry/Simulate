@testable import FlightDeckKit
import Testing

@Suite("Route extent")
struct RouteExtentTests {
    private func extent(_ points: [(Double, Double)]) -> RouteExtent? {
        RouteExtent(points.map { latitude, longitude in
            FlightPlanWaypoint(
                pointKey: "\(latitude),\(longitude)", ident: "P", kind: .airport, name: "P",
                latitudeDeg: latitude, longitudeDeg: longitude
            )
        })
    }

    @Test("Covers every point of the route")
    func coversAll() throws {
        let extent = try #require(extent([(40, -74), (42, -80), (38, -76)]))
        #expect(extent.centerLatitudeDeg == 40)
        #expect(extent.centerLongitudeDeg == -77)
        #expect(extent.latitudeSpanDeg == 4)
        #expect(extent.longitudeSpanDeg == 6)
    }

    @Test("Crosses the antimeridian the short way")
    func antimeridian() throws {
        let extent = try #require(extent([(35, 140), (50, 175), (55, -170), (37, -122)]))
        #expect(extent.longitudeSpanDeg == 98)
        #expect(extent.centerLongitudeDeg == -171)
    }

    @Test("A route without points has no extent")
    func empty() {
        #expect(extent([]) == nil)
    }
}
