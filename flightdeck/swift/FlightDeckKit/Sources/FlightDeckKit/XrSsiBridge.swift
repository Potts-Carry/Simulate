import CoreGraphics
import Foundation
import ImageIO
import flightdeck_ffiFFI

/// Operating mode of the floating 3D Spatial Situation Instrument (`SSI`).
public enum XrSsiMode: String, Codable, CaseIterable, Identifiable, Sendable {
    case hidden
    case floatingGlobe = "floating_globe"
    case vrPlanning = "vr_planning"

    public var id: String { rawValue }
}

/// Physical clip-volume shape for ``XrSsiMode/floatingGlobe``.
public enum XrSsiClipShape: String, Codable, CaseIterable, Identifiable, Sendable {
    case sphere
    case cylinder

    public var id: String { rawValue }
}

/// Effective cabin-space clip volume emitted inside ``XrSsiRenderFrame``.
public enum XrSsiClipVolume: Codable, Equatable, Sendable {
    case spherical(radiusM: Float)
    case cylindrical(radiusM: Float, halfHeightM: Float)
    case unbounded

    private enum CodingKeys: String, CodingKey {
        case kind
        case radiusM = "radius_m"
        case halfHeightM = "half_height_m"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let kind = try c.decode(String.self, forKey: .kind)
        switch kind {
        case "spherical":
            self = .spherical(radiusM: try c.decode(Float.self, forKey: .radiusM))
        case "cylindrical":
            self = .cylindrical(
                radiusM: try c.decode(Float.self, forKey: .radiusM),
                halfHeightM: try c.decode(Float.self, forKey: .halfHeightM)
            )
        case "unbounded":
            self = .unbounded
        default:
            throw DecodingError.dataCorruptedError(forKey: .kind, in: c, debugDescription: "Unknown clip kind: \(kind)")
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .spherical(let radiusM):
            try c.encode("spherical", forKey: .kind)
            try c.encode(radiusM, forKey: .radiusM)
        case .cylindrical(let radiusM, let halfHeightM):
            try c.encode("cylindrical", forKey: .kind)
            try c.encode(radiusM, forKey: .radiusM)
            try c.encode(halfHeightM, forKey: .halfHeightM)
        case .unbounded:
            try c.encode("unbounded", forKey: .kind)
        }
    }
}

/// Independent orientation mode for the floating 3D `SSI`.
public enum XrSsiOrientationMode: String, Codable, CaseIterable, Identifiable, Sendable {
    case northUp = "north_up"
    case headingUp = "heading_up"

    public var id: String { rawValue }
    public var shortLabel: String { self == .northUp ? "N-UP" : "HDG-UP" }
}

/// Operator intent dispatched into the pure-Rust `flightdeck-core::ssi` reducer.
public enum XrSsiIntent: Codable, Equatable, Sendable {
    case setMode(XrSsiMode)
    case toggleVrPlanning
    case pinchZoom(factor: Double)
    case orbitDrag(deltaYawDeg: Float, deltaTiltDeg: Float)
    case twoHandRotate(deltaYawDeg: Float)
    case endRotateGesture
    case twoHandTilt(deltaTiltDeg: Float)
    case endTiltGesture
    case setOrientationMode(XrSsiOrientationMode)
    case toggleOrientationMode
    case setInteractionFocus(focused: Bool, gestureActive: Bool)
    case panGeo(deltaEastM: Double, deltaNorthM: Double)
    case recenterOwnship
    case setClipShape(XrSsiClipShape)
    case selectTrack(UInt64?)
    case selectWaypoint(Int?)
    /// Four WGS-84 `[latDeg, lonDeg]` corners `[NW, NE, SE, SW]`, or `nil` to clear the pinned d-TPP quad.
    case setPinnedPlateQuad(corners: [[Double]]?)

    private enum CodingKeys: String, CodingKey {
        case type
        case mode
        case factor
        case deltaYawDeg = "delta_yaw_deg"
        case deltaTiltDeg = "delta_tilt_deg"
        case deltaEastM = "delta_east_m"
        case deltaNorthM = "delta_north_m"
        case focused
        case gestureActive = "gesture_active"
        case shape
        case trackId = "track_id"
        case index
        case corners
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let type = try c.decode(String.self, forKey: .type)
        switch type {
        case "set_mode":
            self = .setMode(try c.decode(XrSsiMode.self, forKey: .mode))
        case "toggle_vr_planning":
            self = .toggleVrPlanning
        case "pinch_zoom":
            self = .pinchZoom(factor: try c.decode(Double.self, forKey: .factor))
        case "orbit_drag":
            self = .orbitDrag(
                deltaYawDeg: try c.decode(Float.self, forKey: .deltaYawDeg),
                deltaTiltDeg: try c.decode(Float.self, forKey: .deltaTiltDeg)
            )
        case "two_hand_rotate":
            self = .twoHandRotate(deltaYawDeg: try c.decode(Float.self, forKey: .deltaYawDeg))
        case "end_rotate_gesture":
            self = .endRotateGesture
        case "two_hand_tilt":
            self = .twoHandTilt(deltaTiltDeg: try c.decode(Float.self, forKey: .deltaTiltDeg))
        case "end_tilt_gesture":
            self = .endTiltGesture
        case "set_orientation_mode":
            self = .setOrientationMode(try c.decode(XrSsiOrientationMode.self, forKey: .mode))
        case "toggle_orientation_mode":
            self = .toggleOrientationMode
        case "set_interaction_focus":
            self = .setInteractionFocus(
                focused: try c.decode(Bool.self, forKey: .focused),
                gestureActive: try c.decode(Bool.self, forKey: .gestureActive)
            )
        case "pan_geo":
            self = .panGeo(
                deltaEastM: try c.decode(Double.self, forKey: .deltaEastM),
                deltaNorthM: try c.decode(Double.self, forKey: .deltaNorthM)
            )
        case "recenter_ownship":
            self = .recenterOwnship
        case "set_clip_shape":
            self = .setClipShape(try c.decode(XrSsiClipShape.self, forKey: .shape))
        case "select_track":
            self = .selectTrack(try c.decodeIfPresent(UInt64.self, forKey: .trackId))
        case "select_waypoint":
            self = .selectWaypoint(try c.decodeIfPresent(Int.self, forKey: .index))
        case "set_pinned_plate_quad":
            self = .setPinnedPlateQuad(corners: try c.decodeIfPresent([[Double]].self, forKey: .corners))
        default:
            throw DecodingError.dataCorruptedError(forKey: .type, in: c, debugDescription: "Unknown SSI intent: \(type)")
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case .setMode(let mode):
            try c.encode("set_mode", forKey: .type)
            try c.encode(mode, forKey: .mode)
        case .toggleVrPlanning:
            try c.encode("toggle_vr_planning", forKey: .type)
        case .pinchZoom(let factor):
            try c.encode("pinch_zoom", forKey: .type)
            try c.encode(factor, forKey: .factor)
        case .orbitDrag(let dYaw, let dTilt):
            try c.encode("orbit_drag", forKey: .type)
            try c.encode(dYaw, forKey: .deltaYawDeg)
            try c.encode(dTilt, forKey: .deltaTiltDeg)
        case .twoHandRotate(let dYaw):
            try c.encode("two_hand_rotate", forKey: .type)
            try c.encode(dYaw, forKey: .deltaYawDeg)
        case .endRotateGesture:
            try c.encode("end_rotate_gesture", forKey: .type)
        case .twoHandTilt(let dTilt):
            try c.encode("two_hand_tilt", forKey: .type)
            try c.encode(dTilt, forKey: .deltaTiltDeg)
        case .endTiltGesture:
            try c.encode("end_tilt_gesture", forKey: .type)
        case .setOrientationMode(let mode):
            try c.encode("set_orientation_mode", forKey: .type)
            try c.encode(mode, forKey: .mode)
        case .toggleOrientationMode:
            try c.encode("toggle_orientation_mode", forKey: .type)
        case .setInteractionFocus(let focused, let gestureActive):
            try c.encode("set_interaction_focus", forKey: .type)
            try c.encode(focused, forKey: .focused)
            try c.encode(gestureActive, forKey: .gestureActive)
        case .panGeo(let dEast, let dNorth):
            try c.encode("pan_geo", forKey: .type)
            try c.encode(dEast, forKey: .deltaEastM)
            try c.encode(dNorth, forKey: .deltaNorthM)
        case .recenterOwnship:
            try c.encode("recenter_ownship", forKey: .type)
        case .setClipShape(let shape):
            try c.encode("set_clip_shape", forKey: .type)
            try c.encode(shape, forKey: .shape)
        case .selectTrack(let trackId):
            try c.encode("select_track", forKey: .type)
            try c.encode(trackId, forKey: .trackId)
        case .selectWaypoint(let index):
            try c.encode("select_waypoint", forKey: .type)
            try c.encode(index, forKey: .index)
        case .setPinnedPlateQuad(let corners):
            try c.encode("set_pinned_plate_quad", forKey: .type)
            try c.encode(corners, forKey: .corners)
        }
    }
}

/// Projected route waypoint marker inside ``XrSsiRenderFrame``.
public struct XrSsiWaypointMarker: Codable, Equatable, Sendable {
    public let index: Int
    public let ident: String
    public let enuM: [Float]
    public let selected: Bool

    enum CodingKeys: String, CodingKey {
        case index
        case ident
        case enuM = "enu_m"
        case selected
    }
}

/// Projected ownship marker inside ``XrSsiRenderFrame``.
public struct XrSsiOwnshipMarker: Codable, Equatable, Sendable {
    public let enuM: [Float]
    public let headingTrueDeg: Float
    public let pitchDeg: Float
    public let rollDeg: Float

    enum CodingKeys: String, CodingKey {
        case enuM = "enu_m"
        case headingTrueDeg = "heading_true_deg"
        case pitchDeg = "pitch_deg"
        case rollDeg = "roll_deg"
    }
}

/// Projected traffic target marker inside ``XrSsiRenderFrame`` (Panel ADS-B prioritized).
public struct XrSsiTrafficMarker: Codable, Equatable, Sendable {
    public let trackId: UInt64
    public let addressHex: String
    public let callsign: String
    public let altitudeTag: String
    public let enuM: [Float]
    public let velocityEnuMps: [Float]
    public let headingTrueDeg: Float?
    public let threat: UInt8
    public let panelSourced: Bool
    public let selected: Bool
    public let onGround: Bool

    enum CodingKeys: String, CodingKey {
        case trackId = "track_id"
        case addressHex = "address_hex"
        case callsign
        case altitudeTag = "altitude_tag"
        case enuM = "enu_m"
        case velocityEnuMps = "velocity_enu_mps"
        case headingTrueDeg = "heading_true_deg"
        case threat
        case panelSourced = "panel_sourced"
        case selected
        case onGround = "on_ground"
    }
}

/// Compact projected airspace ring inside ``XrSsiRenderFrame``.
public struct XrSsiAirspaceRing: Codable, Equatable, Sendable {
    public let airspaceKey: String
    public let label: String
    public let rgb: [Float]
    public let active: Bool
    public let ownshipInside: Bool
    public let floorM: Float
    public let ceilM: Float
    public let ringSegmentsEnuM: [[[Float]]]

    enum CodingKeys: String, CodingKey {
        case airspaceKey = "airspace_key"
        case label
        case rgb
        case active
        case ownshipInside = "ownship_inside"
        case floorM = "floor_m"
        case ceilM = "ceil_m"
        case ringSegmentsEnuM = "ring_segments_enu_m"
    }
}

/// Complete decoded frame driving Pass 2 floating 3D `SSI` and Pass 1/3 `VR Planning`.
public struct XrSsiRenderFrame: Codable, Equatable, Sendable {
    public let mode: XrSsiMode
    public let targetMode: XrSsiMode
    public let transitionT: Float
    public let opaqueEnvironment: Bool
    public let clipVolume: XrSsiClipVolume
    public let anchorOffsetCabinM: [Float]
    public let physicalRadiusM: Float
    public let zoomScaleMPerM: Double
    public let metersPerWorldMeter: Double
    public let centerLatDeg: Double
    public let centerLonDeg: Double
    public let centerAltM: Double
    public let followOwnship: Bool
    public let orientationMode: XrSsiOrientationMode
    public let effectiveMapBearingDeg: Float
    public let isManuallyRotated: Bool
    public let edgeFadeActive: Bool
    public let yawOffsetDeg: Float
    public let manualTiltOffsetDeg: Float
    public let tiltDeg: Float
    public let selectedTrackId: UInt64?
    public let selectedWaypointIndex: Int?
    public let routeSegmentsEnuM: [[[Float]]]
    public let waypointMarkers: [XrSsiWaypointMarker]
    public let ownshipMarker: XrSsiOwnshipMarker?
    public let trafficMarkers: [XrSsiTrafficMarker]
    public let airspaceRings: [XrSsiAirspaceRing]
    public let plateQuadEnuM: [[Float]]?

    enum CodingKeys: String, CodingKey {
        case mode
        case targetMode = "target_mode"
        case transitionT = "transition_t"
        case opaqueEnvironment = "opaque_environment"
        case clipVolume = "clip_volume"
        case anchorOffsetCabinM = "anchor_offset_cabin_m"
        case physicalRadiusM = "physical_radius_m"
        case zoomScaleMPerM = "zoom_scale_m_per_m"
        case metersPerWorldMeter = "meters_per_world_meter"
        case centerLatDeg = "center_lat_deg"
        case centerLonDeg = "center_lon_deg"
        case centerAltM = "center_alt_m"
        case followOwnship = "follow_ownship"
        case orientationMode = "orientation_mode"
        case effectiveMapBearingDeg = "effective_map_bearing_deg"
        case isManuallyRotated = "is_manually_rotated"
        case edgeFadeActive = "edge_fade_active"
        case yawOffsetDeg = "yaw_offset_deg"
        case manualTiltOffsetDeg = "manual_tilt_offset_deg"
        case tiltDeg = "tilt_deg"
        case selectedTrackId = "selected_track_id"
        case selectedWaypointIndex = "selected_waypoint_index"
        case routeSegmentsEnuM = "route_segments_enu_m"
        case waypointMarkers = "waypoint_markers"
        case ownshipMarker = "ownship_marker"
        case trafficMarkers = "traffic_markers"
        case airspaceRings = "airspace_rings"
        case plateQuadEnuM = "plate_quad_enu_m"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        mode = try c.decode(XrSsiMode.self, forKey: .mode)
        targetMode = try c.decode(XrSsiMode.self, forKey: .targetMode)
        transitionT = try c.decode(Float.self, forKey: .transitionT)
        opaqueEnvironment = try c.decode(Bool.self, forKey: .opaqueEnvironment)
        clipVolume = try c.decode(XrSsiClipVolume.self, forKey: .clipVolume)
        anchorOffsetCabinM = try c.decode([Float].self, forKey: .anchorOffsetCabinM)
        physicalRadiusM = try c.decode(Float.self, forKey: .physicalRadiusM)
        zoomScaleMPerM = try c.decode(Double.self, forKey: .zoomScaleMPerM)
        metersPerWorldMeter = try c.decode(Double.self, forKey: .metersPerWorldMeter)
        centerLatDeg = try c.decode(Double.self, forKey: .centerLatDeg)
        centerLonDeg = try c.decode(Double.self, forKey: .centerLonDeg)
        centerAltM = try c.decode(Double.self, forKey: .centerAltM)
        followOwnship = try c.decode(Bool.self, forKey: .followOwnship)
        orientationMode = try c.decodeIfPresent(XrSsiOrientationMode.self, forKey: .orientationMode) ?? .headingUp
        effectiveMapBearingDeg = try c.decodeIfPresent(Float.self, forKey: .effectiveMapBearingDeg) ?? 0.0
        isManuallyRotated = try c.decodeIfPresent(Bool.self, forKey: .isManuallyRotated) ?? false
        edgeFadeActive = try c.decodeIfPresent(Bool.self, forKey: .edgeFadeActive)
            ?? (zoomScaleMPerM < XrSsiSubfrustumBuilder.wholeEarthFitZoomMPerM)
        yawOffsetDeg = try c.decode(Float.self, forKey: .yawOffsetDeg)
        manualTiltOffsetDeg = try c.decodeIfPresent(Float.self, forKey: .manualTiltOffsetDeg) ?? 0.0
        tiltDeg = try c.decode(Float.self, forKey: .tiltDeg)
        selectedTrackId = try c.decodeIfPresent(UInt64.self, forKey: .selectedTrackId)
        selectedWaypointIndex = try c.decodeIfPresent(Int.self, forKey: .selectedWaypointIndex)
        routeSegmentsEnuM = try c.decode([[[Float]]].self, forKey: .routeSegmentsEnuM)
        waypointMarkers = try c.decode([XrSsiWaypointMarker].self, forKey: .waypointMarkers)
        ownshipMarker = try c.decodeIfPresent(XrSsiOwnshipMarker.self, forKey: .ownshipMarker)
        trafficMarkers = try c.decode([XrSsiTrafficMarker].self, forKey: .trafficMarkers)
        airspaceRings = try c.decode([XrSsiAirspaceRing].self, forKey: .airspaceRings)
        plateQuadEnuM = try c.decodeIfPresent([[Float]].self, forKey: .plateQuadEnuM)
    }
}

extension FlightDeckController {
    /// Applies a pure-Rust SSI operator intent (`set_mode`, `pinch_zoom`, `orbit_drag`, etc.)
    /// directly under `FfiSessionHandle`'s lock (safe from the 90 Hz render thread).
    @discardableResult
    nonisolated public func applySsiIntent(_ intent: XrSsiIntent) -> Bool {
        guard let jsonData = try? JSONEncoder().encode(intent),
              let jsonStr = String(data: jsonData, encoding: .utf8) else {
            return false
        }
        return sessionHandle.withSession { session in
            jsonStr.withCString { cStr in
                flightdeck_session_ssi_apply_intent_json(session, cStr)
            }
        } ?? false
    }

    /// Advances the pure-Rust SSI animation state by `dtSec` and fetches the latest ``XrSsiRenderFrame``.
    nonisolated public func stepAndFetchSsiFrame(dtSec: Float, nowMs: UInt64) -> XrSsiRenderFrame? {
        let data: Data? = sessionHandle.withSession { session in
            flightdeck_session_ssi_step(session, dtSec)
            let buf = flightdeck_session_ssi_frame_json(session, nowMs)
            defer { flightdeck_byte_buffer_free(buf) }
            guard let ptr = buf.ptr, buf.len > 0 else { return nil }
            return Data(bytes: ptr, count: buf.len)
        } ?? nil
        guard let data else { return nil }
        return try? JSONDecoder().decode(XrSsiRenderFrame.self, from: data)
    }

    /// Synchronizes ``pinnedMapPlate`` WGS-84 corners (`[NW, NE, SE, SW]` `[lat, lon]`) into the SSI engine.
    func syncPinnedPlateQuadToSsi() {
        guard let plate = pinnedMapPlate, plate.cornersLonLat.count >= 8 else {
            _ = applySsiIntent(.setPinnedPlateQuad(corners: nil))
            return
        }
        let c = plate.cornersLonLat
        let cornersLatLon: [[Double]] = [
            [c[1], c[0]],
            [c[3], c[2]],
            [c[5], c[4]],
            [c[7], c[6]],
        ]
        _ = applySsiIntent(.setPinnedPlateQuad(corners: cornersLatLon))
    }

    /// Decodes the currently pinned d-TPP procedure plate PNG into a `CGImage` for Metal draping.
    public func pinnedPlateRgbaImage() -> CGImage? {
        guard let url = pinnedMapPlate?.pngFileUrl,
              FileManager.default.fileExists(atPath: url.path),
              let source = CGImageSourceCreateWithURL(url as CFURL, nil) else {
            return nil
        }
        return CGImageSourceCreateImageAtIndex(source, 0, nil)
    }

    /// Applies a VR Planning waypoint mutation (add, replace, or delete), persists the updated
    /// `FlightPlanRecord` into `UserStore`, and schedules an encrypted `doc-sync` push.
    @discardableResult
    public func applyVrPlanningWaypointEdit(
        latDeg: Double,
        lonDeg: Double,
        deleteIndex: Int? = nil,
        replaceIndex: Int? = nil
    ) -> Bool {
        if let deleteIndex {
            guard deleteIndex >= 0, deleteIndex < flightPlanWaypoints.count else { return false }
            removeFlightPlanWaypoint(at: deleteIndex)
            return persistActiveVrFlightPlanAndQueueSync()
        }

        guard latDeg.isFinite, lonDeg.isFinite,
              (-90.0...90.0).contains(latDeg),
              (-180.0...180.0).contains(lonDeg) else {
            return false
        }

        // Snap to a nearby published NAV fix within 1.5 NM; otherwise create a custom GPS waypoint.
        let nearby = nearbyNavigationCandidates(
            latitudeDeg: latDeg,
            longitudeDeg: lonDeg,
            maxRadiusNm: 1.5,
            limit: 4
        )
        let point = nearby.first?.point ?? makeHeldCoordinatePoint(
            latitudeDeg: latDeg,
            longitudeDeg: lonDeg,
            groundElevationMeters: 0.0
        )

        if let replaceIndex {
            guard replaceIndex >= 0, replaceIndex < flightPlanWaypoints.count else { return false }
            let targetId = flightPlanWaypoints[replaceIndex].id
            guard replaceFlightPlanWaypoint(id: targetId, with: point) else { return false }
        } else {
            _ = insertFlightPlanPointOptimally(point)
        }
        return persistActiveVrFlightPlanAndQueueSync()
    }

    private func persistActiveVrFlightPlanAndQueueSync() -> Bool {
        let nowUnix = Int64(Date().timeIntervalSince1970)
        do {
            let record: FlightPlanRecord
            if var existing = activeMatchingFlightPlanRecord(),
               case .draft = existing.filing {
                if let dep = flightPlanWaypoints.first?.ident,
                   let dest = flightPlanWaypoints.last?.ident,
                   flightPlanWaypoints.count >= 2 {
                    existing.plan.departure = .airportIdentifier(dep)
                    existing.plan.destination = .airportIdentifier(dest)
                    existing.plan.routeRaw = flightPlanWaypoints.map(\.ident).joined(separator: " ")
                }
                existing.updatedAtUnix = nowUnix
                record = existing
            } else {
                record = try createFlightPlanDraftFromActiveRoute(nowUnix: nowUnix)
            }
            try saveFlightPlanRecord(record)
            return true
        } catch {
            return false
        }
    }
}
