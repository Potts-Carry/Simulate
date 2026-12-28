import FlightDeckKit
import Foundation
import Observation

/// A change of the map view. What is nil stays as it is, or goes on to where it is moving already.
struct PadMapCameraMove: Equatable {
    var place: MapPlace?
    var zoom: Double?
    var bearingDeg: Double?
    var pitchDeg: Double?
    /// The pilot did not ask for this move, so it takes the time to be followed with the eyes.
    var isUnasked = false

    func continuing(_ earlier: PadMapCameraMove?) -> PadMapCameraMove {
        guard let earlier else { return self }
        return PadMapCameraMove(
            place: place ?? earlier.place, zoom: zoom ?? earlier.zoom,
            bearingDeg: bearingDeg ?? earlier.bearingDeg, pitchDeg: pitchDeg ?? earlier.pitchDeg,
            isUnasked: isUnasked
        )
    }
}

extension PadMapCameraMove {
    /// Goes to all of a saved view.
    init(to view: OrbitCameraState) {
        self.init(
            place: MapPlace(latitudeDeg: view.latitude, longitudeDeg: view.longitude), zoom: view.zoom,
            bearingDeg: view.bearingDeg, pitchDeg: view.pitchDeg
        )
    }

    /// Goes to a place with the map lying flat, or leaning by `pitchDeg`.
    init(latitudeDeg: Double, longitudeDeg: Double, zoom: Double, bearingDeg: Double? = nil, pitchDeg: Double = 0) {
        self.init(
            place: MapPlace(latitudeDeg: latitudeDeg, longitudeDeg: longitudeDeg), zoom: zoom,
            bearingDeg: bearingDeg, pitchDeg: pitchDeg
        )
    }
}

extension OrbitCameraState {
    /// Steepest view that still has ground at the top of the map, from this far out.
    static func steepestPitch(forEquatorialZoom zoom: Double) -> Double {
        min(max((zoom - 2.4) / 3, 0), 1) * 82
    }
}

/// Where the map camera points, and what the controls and cards on the map ask of it. The map draws
/// up to 120 times a second; only a view that reads one of these values follows it.
@Observable
@MainActor
final class PadMapCamera {
    private(set) var bearingDeg = 0.0
    private(set) var pitchDeg = 0.0
    /// Whether the map leans, or is on its way to. A control shows what the pilot asked for at once.
    private(set) var isTilted = false
    /// Whether north is at the top, or on its way there.
    private(set) var isNorthUp = true
    /// Whether the map is near enough to lean over.
    private(set) var canTilt = false

    /// How near the map is. No view may be drawn from it, so it is not watched.
    @ObservationIgnored private(set) var zoom = 0.0
    @ObservationIgnored private(set) var requestedMove: PadMapCameraMove?
    /// Wakes a map that draws rarely because nothing on it changes.
    @ObservationIgnored var onRequest: (() -> Void)?

    /// Degrees that a view leans before it counts as tilted.
    static let leastTilt = 12.0
    static let tilt = 60.0

    /// Moves the map to a view. A move to a place leaves the aircraft that the map follows.
    func move(to move: PadMapCameraMove) {
        requestedMove = move.continuing(requestedMove)
        if let pitch = move.pitchDeg { isTilted = pitch >= Self.leastTilt }
        if let bearing = move.bearingDeg { isNorthUp = Self.isNorth(bearing) }
        onRequest?()
    }

    func takeRequestedMove() -> PadMapCameraMove? {
        defer { requestedMove = nil }
        return requestedMove
    }

    /// Takes over the view that is drawn, and where it is moving.
    func show(_ orbit: OrbitCameraState, movingTo goal: PadMapCameraMove?) {
        zoom = orbit.zoom
        let bearing = Self.normalized(orbit.bearingDeg)
        if abs(bearingDeg - bearing) > 1e-4 { bearingDeg = bearing }
        if abs(pitchDeg - orbit.pitchDeg) > 1e-4 { pitchDeg = orbit.pitchDeg }
        let canTilt = OrbitCameraState.steepestPitch(forEquatorialZoom: orbit.equatorialZoom) >= Self.leastTilt
        if self.canTilt != canTilt { self.canTilt = canTilt }
        guard requestedMove == nil else { return }
        let isTilted = (goal?.pitchDeg ?? orbit.pitchDeg) >= Self.leastTilt
        if self.isTilted != isTilted { self.isTilted = isTilted }
        let isNorthUp = Self.isNorth(goal?.bearingDeg ?? bearing)
        if self.isNorthUp != isNorthUp { self.isNorthUp = isNorthUp }
    }

    static func isNorth(_ bearingDeg: Double) -> Bool {
        abs(bearingDeg.remainder(dividingBy: 360)) <= 0.5
    }

    private static func normalized(_ bearingDeg: Double) -> Double {
        let turned = bearingDeg.truncatingRemainder(dividingBy: 360)
        return turned < 0 ? turned + 360 : turned
    }
}
