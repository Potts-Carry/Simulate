import Foundation

/// How fast two fingers zoom and turn the map, for the moment they leave it. Fingers seldom leave the
/// glass together, so what counts is how they moved while both were on it.
public struct MapPinchSpeed: Equatable, Sendable {
    /// Seconds without a move after which the fingers have put the map down.
    private static let rest = 0.1

    private var zoom = 0.0
    private var zoomedAt = -Double.infinity
    private var turn = 0.0
    private var turnedAt = -Double.infinity

    public init() {}

    /// `scale` is how many times as far apart the fingers are as when the pinch began, and `velocity` how
    /// much that changes in a second, as a pinch recognizer gives them.
    public mutating func noteZoom(scale: Double, velocity: Double, at time: TimeInterval) {
        zoom = scale > 0 ? velocity / scale / M_LN2 : 0
        zoomedAt = time
    }

    /// `velocity` is in radians a second, clockwise, as a rotation recognizer gives it.
    public mutating func noteTurn(velocity: Double, at time: TimeInterval) {
        // The bearing at the top of the map goes against the fingers.
        turn = -velocity * 180 / .pi
        turnedAt = time
    }

    /// Zoom levels a second at `time`, towards the ground when positive.
    public func zoomVelocity(at time: TimeInterval) -> Double {
        time - zoomedAt < Self.rest ? zoom : 0
    }

    /// Degrees of bearing a second at `time`.
    public func bearingVelocity(at time: TimeInterval) -> Double {
        time - turnedAt < Self.rest ? turn : 0
    }
}
