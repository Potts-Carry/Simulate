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
        speed.noteTurn(velocity: .pi, at: 10)
        #expect(abs(speed.bearingVelocity(at: 10.02) + 180) < 1e-9)
        #expect(speed.zoomVelocity(at: 10.02) == 0)
    }

    /// Apple Maps stops at once below a speed of the recognizer between 2.94 and 3.23 for a pinch either
    /// way, and between 2.8 and 3.4 for a turn. How far apart the fingers are by then does not matter.
    @Test("Slow fingers put the map down where it is", arguments: [1.0, -1.0])
    func slow(way: Double) {
        var speed = MapPinchSpeed()
        for scale in [0.25, 0.5, 2, 4] {
            speed.noteZoom(scale: scale, velocity: way * 2.94, at: 10)
            #expect(speed.zoomVelocity(at: 10.02) == 0)
            speed.noteZoom(scale: scale, velocity: way * 3.23, at: 10)
            #expect(speed.zoomVelocity(at: 10.02) * way > 0)
        }
        speed.noteTurn(velocity: way * 2.8, at: 10)
        #expect(speed.bearingVelocity(at: 10.02) == 0)
        speed.noteTurn(velocity: way * 3.4, at: 10)
        #expect(speed.bearingVelocity(at: 10.02) * way < 0)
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
