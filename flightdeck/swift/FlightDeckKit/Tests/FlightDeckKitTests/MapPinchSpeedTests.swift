import FlightDeckKit
import Testing

@Suite("Speed of a pinch on the map")
struct MapPinchSpeedTests {
    @Test("Fingers twice as far apart, spreading by five of the first distances a second, zoom 3.6 levels a second")
    func zoom() {
        var speed = MapPinchSpeed()
        speed.noteZoom(scale: 2, velocity: 5, at: 10)
        #expect(abs(speed.zoomVelocity(at: 10.02) - 3.607) < 0.001)
        speed.noteZoom(scale: 0.5, velocity: -5, at: 10)
        #expect(abs(speed.zoomVelocity(at: 10.02) + 14.427) < 0.001)
        #expect(speed.bearingVelocity(at: 10.02) == 0)
    }

    @Test("Fingers that turn clockwise bring a bearing further left to the top")
    func turn() {
        var speed = MapPinchSpeed()
        speed.noteTurn(velocity: .pi / 2, at: 10)
        #expect(abs(speed.bearingVelocity(at: 10.02) + 90) < 1e-9)
        #expect(speed.zoomVelocity(at: 10.02) == 0)
    }

    @Test("Fingers that rest before they leave have stopped the map")
    func rest() {
        var speed = MapPinchSpeed()
        speed.noteZoom(scale: 2, velocity: 5, at: 10)
        speed.noteTurn(velocity: 3, at: 10.05)
        #expect(speed.zoomVelocity(at: 10.12) == 0)
        #expect(speed.bearingVelocity(at: 10.12) != 0)
        #expect(speed.bearingVelocity(at: 10.2) == 0)
        #expect(MapPinchSpeed().zoomVelocity(at: 0) == 0)
    }
}
