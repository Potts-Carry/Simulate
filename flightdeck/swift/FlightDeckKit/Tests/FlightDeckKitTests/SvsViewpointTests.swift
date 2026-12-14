import Testing
@testable import FlightDeckKit

/// SVS without GNSS keeps rendering but must say where the view really is (design-briefing-map §6.3).
@Suite("SVS viewpoint label")
struct SvsViewpointTests {
    @Test("A GNSS view has no label")
    func gnssHasNoLabel() {
        let vp = SvsViewpoint(latitudeDeg: 40.69, longitudeDeg: -74.17, headingDeg: 40, source: .gnss)
        #expect(vp.fallbackLabel == nil)
    }

    @Test("Fallback views name the source, position and heading")
    func fallbackLabels() {
        let center = SvsViewpoint(latitudeDeg: 40.6925, longitudeDeg: -74.1687, headingDeg: 1, source: .mapCenter)
        #expect(center.fallbackLabel == "View: map center 40.69N 74.17W 001° · no GNSS")
        let stale = SvsViewpoint(latitudeDeg: -33.95, longitudeDeg: 151.18, headingDeg: 359.6, source: .staleOwnship)
        #expect(stale.fallbackLabel == "View: last position 33.95S 151.18E 000° · no GNSS")
    }

    @Test("Rounding to label precision hides per-frame jitter")
    func rounding() {
        let a = SvsViewpoint(latitudeDeg: 40.69251, longitudeDeg: -74.16871, headingDeg: 1.2, source: .mapCenter)
        let b = SvsViewpoint(latitudeDeg: 40.69259, longitudeDeg: -74.16879, headingDeg: 0.9, source: .mapCenter)
        #expect(a.displayRounded == b.displayRounded)
    }
}

@Suite("SVS departure viewpoint")
struct SvsDepartureViewpointTests {
    private static func wp(_ ident: String, _ lat: Double, _ lon: Double) -> FlightPlanWaypoint {
        FlightPlanWaypoint(ident: ident, kind: .airport, name: ident, latitudeDeg: lat, longitudeDeg: lon)
    }

    @Test("Stands over the departure airport facing the first leg")
    func departureFacesFirstLeg() throws {
        // KEWR -> N51 (Solberg) is a south-westerly leg.
        let vp = try #require(SvsDepartureViewpoint.make(waypoints: [
            Self.wp("KEWR", 40.6925, -74.1687), Self.wp("N51", 40.5832, -74.7365),
        ]))
        #expect(vp.ident == "KEWR")
        #expect(vp.latitudeDeg == 40.6925)
        #expect(vp.courseDeg > 250 && vp.courseDeg < 260)
        #expect(SvsViewpoint(latitudeDeg: vp.latitudeDeg, longitudeDeg: vp.longitudeDeg,
                             headingDeg: vp.courseDeg, source: .departure(ident: vp.ident))
            .fallbackLabel?.hasPrefix("View: departure KEWR 25") == true)
    }

    @Test("A point next to the airport does not set the course")
    func skipsNearbyPoint() throws {
        let vp = try #require(SvsDepartureViewpoint.make(waypoints: [
            Self.wp("KEWR", 40.6925, -74.1687),
            Self.wp("RW22R", 40.6930, -74.1690),
            Self.wp("KTEB", 40.8501, -74.0608),
        ]))
        #expect(vp.courseDeg > 20 && vp.courseDeg < 35)
    }

    @Test("No flight plan, no departure view")
    func needsTwoPoints() {
        #expect(SvsDepartureViewpoint.make(waypoints: []) == nil)
        #expect(SvsDepartureViewpoint.make(waypoints: [Self.wp("KEWR", 40.69, -74.17)]) == nil)
    }
}
