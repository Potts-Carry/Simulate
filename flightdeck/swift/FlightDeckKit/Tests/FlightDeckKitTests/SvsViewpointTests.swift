import Testing
@testable import FlightDeckKit

/// SVS without a position keeps rendering but must say where the view really is (design-briefing-map §6.3).
@Suite("SVS viewpoint and sources")
struct SvsViewpointTests {
    @Test("Only a view from somewhere else than the aircraft says where it stands")
    func substitutePositions() {
        func words(_ source: SvsViewpoint.Source) -> String? {
            SvsViewpoint(latitudeDeg: 40.69, longitudeDeg: -74.17, headingDeg: 40, source: source).substituteWords
        }
        #expect(words(.gnss) == nil)
        #expect(words(.staleOwnship) == "Seen from the last known position")
        #expect(words(.departure(ident: "KEWR")) == "Seen from KEWR along the first leg")
        #expect(words(.mapCenter) == "Seen from the middle of the map")
    }

    @Test("Missing position or attitude is never named as a source", arguments: [
        ("NO GNSS", "NO AHRS", "No position or attitude", true),
        ("PANEL (NO FIX)", "PANEL AHRS", "No position, attitude from the panel", true),
        ("GDL-90 WAAS", "NO IMU", "No attitude, position from the ADS-B receiver", true),
        ("PANEL GNSS", "PANEL AHRS", "Position and attitude from the panel", false),
        ("PANEL GNSS", "PANEL GNSS+IMU", "Position from the panel, attitude from this device", false),
    ])
    func sources(navigation: String, attitude: String, text: String, isIncomplete: Bool) {
        var status = PanelAndSurveillanceStatus()
        status.navSource = navigation
        status.attitudeSource = attitude
        #expect(status.svsSources == SvsSourceSummary(text: text, isIncomplete: isIncomplete))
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
