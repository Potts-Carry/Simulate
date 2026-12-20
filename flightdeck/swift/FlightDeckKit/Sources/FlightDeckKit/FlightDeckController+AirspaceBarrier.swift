import Foundation
import flightdeck_ffiFFI

/// MapLibre `global-state` parameters driving unified fixed-wing / UAV soft air-wall proximity
/// highlighting on both iPad and Vision Pro.
public struct AirspaceBarrierGlobalState: Codable, Equatable, Sendable {
    public let mercX: Double
    public let mercY: Double
    public let altM: Double
    public let metersPerMerc: Double
    public let velEastMps: Double
    public let velNorthMps: Double
    public let velUpMps: Double
    public let stopHorizM: Double
    public let warnHorizM: Double
    public let stopVertM: Double
    public let warnVertM: Double

    enum CodingKeys: String, CodingKey {
        case mercX = "merc_x"
        case mercY = "merc_y"
        case altM = "alt_m"
        case metersPerMerc = "meters_per_merc"
        case velEastMps = "vel_east_mps"
        case velNorthMps = "vel_north_mps"
        case velUpMps = "vel_up_mps"
        case stopHorizM = "stop_horiz_m"
        case warnHorizM = "warn_horiz_m"
        case stopVertM = "stop_vert_m"
        case warnVertM = "warn_vert_m"
    }

    /// Key/value pairs matching MapLibre `TranslucentPatternUniforms` `global-state` keys.
    public var mapLibreGlobalStateEntries: [(String, Double)] {
        [
            ("airspace-barrier-merc-x", mercX),
            ("airspace-barrier-merc-y", mercY),
            ("airspace-barrier-alt-m", altM),
            ("airspace-barrier-mpm", metersPerMerc),
            ("airspace-barrier-ve", velEastMps),
            ("airspace-barrier-vn", velNorthMps),
            ("airspace-barrier-vu", velUpMps),
            ("airspace-barrier-stop-h", stopHorizM),
            ("airspace-barrier-warn-h", warnHorizM),
            ("airspace-barrier-stop-v", stopVertM),
            ("airspace-barrier-warn-v", warnVertM),
        ]
    }
}

extension FlightDeckController {
    /// Reads the current unified soft air-wall MapLibre global state from Rust (`nil` if no valid
    /// Earth WGS-84 ownship fix is available).
    nonisolated public func airspaceBarrierGlobalState() -> AirspaceBarrierGlobalState? {
        guard let data: Data = sessionHandle.withSession({ session in
            let buf = flightdeck_session_airspace_barrier_json(session)
            defer { flightdeck_byte_buffer_free(buf) }
            guard let ptr = buf.ptr, buf.len > 0 else { return nil }
            return Data(bytes: ptr, count: buf.len)
        }) ?? nil else {
            return nil
        }
        guard data.count > 4 else { return nil }
        return try? JSONDecoder().decode(AirspaceBarrierGlobalState.self, from: data)
    }
}
