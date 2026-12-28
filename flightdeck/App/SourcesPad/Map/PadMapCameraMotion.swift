import FlightDeckKit
import QuartzCore
import UIKit

/// The aircraft as the map follows it.
struct PadFollowedAircraft {
    let place: MapPlace
    /// What points up when the map turns with the aircraft.
    let trackDeg: Double?
}

/// Moves the map camera when no finger does. One motion runs at a time, so that whatever starts, stops
/// or catches the camera finds it in one place. The renderer knows where a motion is after a given
/// time; this keeps when it began and what it is for.
@MainActor
final class PadMapCameraMotion {
    private enum Course {
        /// The map goes on after a finger has thrown it.
        case coast(MaplibreVisionOSPanRelease)
        /// The map goes from one view to another.
        case ease(from: MaplibreVisionOSGlobePose, curve: Int32, duration: CFTimeInterval)
    }

    struct Frame {
        let pose: MaplibreVisionOSGlobePose
        /// North stays at the top from here on.
        let isTurnedNorth: Bool
    }

    private var course: Course?
    private var startedAt: CFTimeInterval = 0
    private var lastDrawnAt: CFTimeInterval = 0
    /// Where the map is moving, for the parts of the view that a motion changes.
    private(set) var goal: PadMapCameraMove?
    private var followed = MapFollowMode.free
    /// On the way to the aircraft, not to be stopped by a touch alone.
    private var isJoiningAircraft = false

    var isRunning: Bool { course != nil }

    /// What the map has moved out from under so far, on its way from one cover to the next.
    private(set) var cover = MapCover()
    private var slide: (from: MapCover, to: MapCover, startedAt: CFTimeInterval)?

    /// Seconds in which a sheet comes up.
    private static let slideDuration = 0.4
    /// Seconds between two pictures after which the eye would see the map skip.
    private static let longestStep = 0.05

    /// Nearer than this the map shows where the aircraft is, not only on which continent.
    private static let farthestFollowed = 8.0
    private static let followZoom = 10.2

    // MARK: - Starting and stopping

    /// Lets the map go on after a pan.
    func coast(_ release: MaplibreVisionOSPanRelease, now: CFTimeInterval) {
        course = .coast(release)
        begin(now)
        goal = nil
        isJoiningAircraft = false
    }

    /// Starts from the view on the map, and goes on to what an earlier move has not reached yet.
    func ease(
        to move: PadMapCameraMove, from pose: MaplibreVisionOSGlobePose, now: CFTimeInterval
    ) {
        var goal = move.continuing(isRunning ? self.goal : nil)
        let zoom = goal.zoom ?? pose.style_zoom
        let latitude = goal.place?.latitudeDeg ?? pose.center_lat
        let steepest = OrbitCameraState.steepestPitch(
            forEquatorialZoom: OrbitCameraState(
                latitude: latitude, longitude: 0, zoom: zoom, pitchDeg: 0, bearingDeg: 0
            ).equatorialZoom
        )
        if (goal.pitchDeg ?? pose.pitch_deg) > steepest { goal.pitchDeg = steepest }
        let (curve, duration) = Self.pace(of: goal, from: pose)
        course = .ease(from: pose, curve: curve, duration: duration)
        begin(now)
        self.goal = goal
        isJoiningAircraft = false
    }

    private func begin(_ now: CFTimeInterval) {
        startedAt = now
        lastDrawnAt = now
    }

    func stop() {
        course = nil
        goal = nil
        isJoiningAircraft = false
    }

    /// Holds the map still under a finger. A map on its way to the aircraft goes on until it is dragged.
    func catchByTouch() -> Bool {
        guard isRunning, !isJoiningAircraft else { return false }
        stop()
        return true
    }

    /// Forgets the aircraft, for a map that was hidden: when it is back, it shows it without a move.
    func reset() {
        stop()
        followed = .free
    }

    // MARK: - Following the aircraft

    /// Joins the aircraft when the pilot chooses to follow it or changes the way it is followed, and
    /// keeps a motion aimed at it while it flies.
    func follow(
        _ mode: MapFollowMode, aircraft: PadFollowedAircraft?, from pose: MaplibreVisionOSGlobePose?, now: CFTimeInterval
    ) {
        guard mode != .free, let aircraft else {
            if mode == .free { followed = .free }
            return
        }
        if followed != mode {
            followed = mode
            // Without a view to start from the map begins at the aircraft.
            if let pose {
                let zoom = (goal?.zoom ?? pose.style_zoom) < Self.farthestFollowed ? Self.followZoom : nil
                ease(to: aim(at: aircraft, zoom: zoom), from: pose, now: now)
                isJoiningAircraft = true
            }
        } else if isRunning {
            goal = aim(at: aircraft, zoom: goal?.zoom).continuing(goal)
        }
    }

    private func aim(at aircraft: PadFollowedAircraft, zoom: Double?) -> PadMapCameraMove {
        PadMapCameraMove(
            place: aircraft.place, zoom: zoom, bearingDeg: followed == .northUp ? 0 : aircraft.trackDeg
        )
    }

    // MARK: - Making room for a sheet

    /// Slides the map out from under what comes to lie over it, and back. Returns whether it moved. A map that
    /// was not on the screen is where it belongs at once.
    func makeRoom(for goal: MapCover, isMapShown: Bool, now: CFTimeInterval) -> Bool {
        if (slide?.to ?? cover) != goal { slide = (cover, goal, now) }
        guard let slide else { return false }
        let isInstant = !isMapShown || UIAccessibility.isReduceMotionEnabled
        let part = isInstant ? 1 : min((now - slide.startedAt) / Self.slideDuration, 1)
        let eased = 1 - pow(1 - part, 3)
        cover = MapCover(
            top: slide.from.top + (slide.to.top - slide.from.top) * eased,
            bottom: slide.from.bottom + (slide.to.bottom - slide.from.bottom) * eased
        )
        if part >= 1 { self.slide = nil }
        return true
    }

    // MARK: - Drawing

    /// The view at `now`, or nil without a motion. The motion is over once it has given its last view.
    func frame(on map: OpaquePointer, now: CFTimeInterval) -> Frame? {
        guard let course else { return nil }
        // After a late picture the map goes on from where it was seen last.
        startedAt += max(now - lastDrawnAt - Self.longestStep, 0)
        lastDrawnAt = now
        let elapsed = now - startedAt
        var pose = MaplibreVisionOSGlobePose()
        let isDrawn: Bool
        var isOver = false
        switch course {
        case var .coast(release):
            isDrawn = maplibre_visionos_decelerate_pan(map, &release, elapsed, &pose, &isOver)
        case .ease(var from, let curve, let duration):
            var to = Self.options(for: goal)
            isDrawn = maplibre_visionos_ease_globe(map, &from, &to, curve, duration, elapsed, &pose)
            isOver = elapsed >= duration
        }
        let isTurnedNorth = isDrawn && isOver && (goal?.bearingDeg).map(PadMapCamera.isNorth) == true
        if isOver || !isDrawn { stop() }
        return isDrawn ? Frame(pose: pose, isTurnedNorth: isTurnedNorth) : nil
    }

    /// The pose that shows `orbit`, which may say only where the map looks.
    static func pose(showing orbit: OrbitCameraState, on map: OpaquePointer) -> MaplibreVisionOSGlobePose? {
        if let pose = orbit.globePose { return pose.cStruct(orbit: orbit) }
        var now = MaplibreVisionOSGlobePose()
        guard maplibre_visionos_get_globe_pose(map, &now) else { return nil }
        var to = MaplibreVisionOSCameraOptions(
            center_lat: orbit.latitude, center_lon: orbit.longitude, zoom: orbit.zoom,
            bearing_deg: orbit.bearingDeg, pitch_deg: orbit.pitchDeg
        )
        var pose = MaplibreVisionOSGlobePose()
        return maplibre_visionos_ease_globe(map, &now, &to, MAPLIBRE_VISIONOS_CURVE_EASE, 0, 0, &pose) ? pose : nil
    }

    private static func options(for goal: PadMapCameraMove?) -> MaplibreVisionOSCameraOptions {
        MaplibreVisionOSCameraOptions(
            center_lat: goal?.place?.latitudeDeg ?? .nan, center_lon: goal?.place?.longitudeDeg ?? .nan,
            zoom: goal?.zoom ?? .nan, bearing_deg: goal?.bearingDeg ?? .nan, pitch_deg: goal?.pitchDeg ?? .nan
        )
    }

    /// The way a move goes and the seconds it takes, as in Apple Maps on iPadOS: a turn or a step to a
    /// place nearby is over before the hand is back, and a long way is flown so that the pilot sees
    /// where it leads.
    private static func pace(
        of goal: PadMapCameraMove, from pose: MaplibreVisionOSGlobePose
    ) -> (curve: Int32, duration: CFTimeInterval) {
        let zooms = abs((goal.zoom ?? pose.style_zoom) - pose.style_zoom)
        // Seconds for the eyes to follow the globe as it turns to its other side.
        let turning = min(turn(to: goal, from: pose) / 120, 1)
        if zooms > 1.5 || pointsAcross(to: goal, from: pose) > 1_500 {
            return (MAPLIBRE_VISIONOS_CURVE_FLY, UIAccessibility.isReduceMotionEnabled ? 0 : 1 + turning)
        }
        let tilt = (goal.pitchDeg ?? pose.pitch_deg) - pose.pitch_deg
        let duration = if abs(tilt) > 6 {
            tilt > 0 ? 0.7 : 0.65
        } else if goal.place != nil || goal.zoom != nil {
            (goal.isUnasked ? 0.8 : 0.4) + turning
        } else {
            goal.bearingDeg != nil ? 0.3 : 0.2
        }
        return (MAPLIBRE_VISIONOS_CURVE_EASE, duration)
    }

    /// Degrees that the globe turns to bring the place to the middle.
    private static func turn(to goal: PadMapCameraMove, from pose: MaplibreVisionOSGlobePose) -> Double {
        guard let place = goal.place else { return 0 }
        let way = RouteLegMetrics.between(
            lat1Deg: pose.center_lat, lon1Deg: pose.center_lon,
            lat2Deg: place.latitudeDeg, lon2Deg: place.longitudeDeg
        )
        return way.distanceMeters / RouteLegMetrics.earthRadiusMeters * 180 / .pi
    }

    /// How far the place is from the middle of the map, in points at the farther of both zooms.
    private static func pointsAcross(to goal: PadMapCameraMove, from pose: MaplibreVisionOSGlobePose) -> Double {
        guard let place = goal.place else { return 0 }
        let zoom = min(goal.zoom ?? pose.style_zoom, pose.style_zoom)
        let east = (place.longitudeDeg - pose.center_lon).remainder(dividingBy: 360)
        let north = (place.latitudeDeg - pose.center_lat) / max(cos(pose.center_lat * .pi / 180), 0.1)
        return hypot(east, north) / 360 * 512 * pow(2, zoom)
    }
}
