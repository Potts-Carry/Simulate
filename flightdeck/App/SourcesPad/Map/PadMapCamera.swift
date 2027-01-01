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
    /// Shows most airspaces with what lies around them.
    static let airspaceZoom = 9.8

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
    /// What the map shows to undo the way it lies.
    private(set) var buttons: MapButtons = []
    /// What the map is drawn on.
    private(set) var ground = MapGround.dark
    /// How the controls over the map look.
    private(set) var controlsTone = MapControlsTone.dark
    /// How bright the drawn map was last where controls stand, from 0 to 1.
    @ObservationIgnored private var brightness = 0.0

    /// How near the map is. No view may be drawn from it, so it is not watched.
    @ObservationIgnored private(set) var zoom = 0.0
    @ObservationIgnored private(set) var requestedMove: PadMapCameraMove?
    /// What lies over the map now. The map slides out from under it.
    @ObservationIgnored private(set) var cover = MapCover()
    /// Where the drawn view is moving.
    @ObservationIgnored private var movingTo: PadMapCameraMove?
    @ObservationIgnored private var turnsWithAircraft = false
    /// Wakes a map that draws rarely because nothing on it changes.
    @ObservationIgnored var onRequest: (() -> Void)?

    /// Moves the map to a view. A move to a place leaves the aircraft that the map follows.
    func move(to move: PadMapCameraMove) {
        requestedMove = move.continuing(requestedMove)
        updateButtons()
        onRequest?()
    }

    /// Where the map will be once it lies still.
    func destination(from drawn: OrbitCameraState) -> MapPose {
        let view = settledView(from: drawn)
        return MapPose(
            latitudeDeg: view.latitude, longitudeDeg: view.longitude, zoom: view.zoom, bearingDeg: view.bearingDeg,
            pitchDeg: view.pitchDeg
        )
    }

    /// What the map shows once it lies still.
    func settledView(from drawn: OrbitCameraState) -> OrbitCameraState {
        guard let goal = requestedMove?.continuing(movingTo) ?? movingTo else { return drawn }
        var view = drawn
        view.latitude = goal.place?.latitudeDeg ?? drawn.latitude
        view.longitude = goal.place?.longitudeDeg ?? drawn.longitude
        view.zoom = goal.zoom ?? drawn.zoom
        view.bearingDeg = goal.bearingDeg ?? drawn.bearingDeg
        view.pitchDeg = goal.pitchDeg ?? drawn.pitchDeg
        // Of the drawn view only.
        view.globePose = nil
        return view
    }

    func setCover(_ cover: MapCover) {
        guard self.cover != cover else { return }
        self.cover = cover
        onRequest?()
    }

    /// Lays a leaning map flat, and leans a flat one over.
    func toggleLean() {
        move(to: PadMapCameraMove(pitchDeg: MapButtons.leanAfterTap(pitchDeg: leanDeg)))
    }

    func takeRequestedMove() -> PadMapCameraMove? {
        defer { requestedMove = nil }
        return requestedMove
    }

    /// Takes over the view that is drawn, where it is moving, and whether it turns with the aircraft.
    func show(_ orbit: OrbitCameraState, movingTo goal: PadMapCameraMove?, following: MapFollowMode) {
        zoom = orbit.zoom
        movingTo = goal
        turnsWithAircraft = following == .trackUp
        let bearing = Self.normalized(orbit.bearingDeg)
        if abs(bearingDeg - bearing) > 1e-4 { bearingDeg = bearing }
        if abs(pitchDeg - orbit.pitchDeg) > 1e-4 { pitchDeg = orbit.pitchDeg }
        updateButtons()
    }

    /// The lean that the map has or is on its way to.
    private var leanDeg: Double { requestedMove?.pitchDeg ?? movingTo?.pitchDeg ?? pitchDeg }

    /// Whoever watches the buttons is told only when one comes or goes, not for each drawn view.
    private func updateButtons() {
        let buttons = MapButtons(
            pitchDeg: leanDeg, bearingDeg: bearingDeg, zoom: zoom,
            turnsWithAircraft: turnsWithAircraft
        )
        if self.buttons != buttons { self.buttons = buttons }
    }

    /// Takes over what the map is drawn on, or how bright the drawn map is where controls stand, from 0 to 1.
    func note(ground: MapGround? = nil, brightness: Double? = nil) {
        if let ground, self.ground != ground { self.ground = ground }
        self.brightness = brightness ?? self.brightness
        let tone = self.ground.tone(brightness: self.brightness, now: controlsTone)
        if controlsTone != tone { controlsTone = tone }
    }

    static func isNorth(_ bearingDeg: Double) -> Bool {
        abs(bearingDeg.remainder(dividingBy: 360)) <= 0.5
    }

    private static func normalized(_ bearingDeg: Double) -> Double {
        let turned = bearingDeg.truncatingRemainder(dividingBy: 360)
        return turned < 0 ? turned + 360 : turned
    }
}
