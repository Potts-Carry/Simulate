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
