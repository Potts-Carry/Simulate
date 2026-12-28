import FlightDeckKit
import Testing

@Suite("Buttons of the map")
struct MapButtonsTests {
    @Test("A flat map with north at the top has none, and each way to turn or lean it brings its own")
    func buttons() {
        func shown(leaning pitchDeg: Double = 0, turned bearingDeg: Double = 0, zoom: Double = 8) -> MapButtons {
            MapButtons(pitchDeg: pitchDeg, bearingDeg: bearingDeg, zoom: zoom, turnsWithAircraft: false)
        }
        #expect(shown().isEmpty)
        #expect(shown(turned: 30) == .compass)
        #expect(shown(leaning: 45) == .layFlat)
        #expect(shown(leaning: 45, turned: 30) == [.layFlat, .compass])
        #expect(shown(zoom: 16) == .lean)
        #expect(shown(leaning: MapButtons.leastLeanDeg / 2).isEmpty)
    }
}
