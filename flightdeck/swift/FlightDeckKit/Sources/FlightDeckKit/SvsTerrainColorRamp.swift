import Foundation
import flightdeck_ffiFFI

/// Terrain shading modes for egocentric 6-DoF Synthetic Vision (`SVS`).
///
/// Per RTCA DO-315 / FAA AC 20-167B, certified SVS never drapes paper VFR sectionals by default;
/// instead it pairs natural hypsometric terrain relief with real-time TAWS relative-altitude hazard
/// coloring, or offers a pure relative-altitude TAWS mode.
public enum SvsTerrainColorMode: String, CaseIterable, Identifiable, Equatable, Sendable {
    /// Hypsometric elevation relief combined with TAWS caution/warning altitude bands (default).
    case reliefTaws = "Relief + TAWS"
    /// Pure TAWS relative-altitude terrain shading relative to the aircraft.
    case relativeTaws = "Relative"
    /// Legacy opt-in mode keeping the active 2D map chart draped inside SVS.
    case mapChart = "Map Chart"

    public var id: String { rawValue }
}

/// Terrain and building colours for synthetic vision. The rules are in Rust, `flightdeck_map::terrain`.
public enum SvsTerrainColorRamp {
    /// The aircraft's height rounded to the step the colours change by.
    public static func quantizedAltitudeM(_ altitudeMslM: Double) -> Double {
        flightdeck_svs_quantized_altitude_m(altitudeMslM)
    }

    /// Whether the aircraft is so low that the ground below it is not coloured as a hazard.
    public static func isGroundInhibited(
        ownshipAltitudeMslM: Double,
        ownshipGroundElevationM: Double?
    ) -> Bool {
        flightdeck_svs_ground_inhibited(ownshipAltitudeMslM, ownshipGroundElevationM ?? .nan)
    }

    /// The `color-relief-color` expression for terrain.
    public static func maplibreExpressionJson(
        mode: SvsTerrainColorMode,
        ownshipAltitudeMslM: Double,
        ownshipGroundElevationM: Double?
    ) -> String {
        text(flightdeck_svs_terrain_color_json(
            mode == .relativeTaws, ownshipAltitudeMslM, ownshipGroundElevationM ?? .nan
        ))
    }

    /// The `fill-extrusion-color` expression for buildings.
    public static func buildingExpressionJson(
        ownshipAltitudeMslM: Double,
        ownshipGroundElevationM: Double?
    ) -> String {
        text(flightdeck_svs_building_color_json(ownshipAltitudeMslM, ownshipGroundElevationM ?? .nan))
    }

    /// `maplibreExpressionJson` as a part of a style.
    public static func maplibreExpressionObject(
        mode: SvsTerrainColorMode,
        ownshipAltitudeMslM: Double,
        ownshipGroundElevationM: Double?
    ) -> [Any] {
        object(maplibreExpressionJson(
            mode: mode,
            ownshipAltitudeMslM: ownshipAltitudeMslM,
            ownshipGroundElevationM: ownshipGroundElevationM
        ))
    }

    /// `buildingExpressionJson` as a part of a style.
    public static func buildingExpressionObject(
        ownshipAltitudeMslM: Double,
        ownshipGroundElevationM: Double?
    ) -> [Any] {
        object(buildingExpressionJson(
            ownshipAltitudeMslM: ownshipAltitudeMslM,
            ownshipGroundElevationM: ownshipGroundElevationM
        ))
    }

    private static func text(_ buffer: FlightDeckByteBuffer) -> String {
        defer { flightdeck_byte_buffer_free(buffer) }
        guard let start = buffer.ptr else { return "" }
        return String(decoding: UnsafeBufferPointer(start: start, count: buffer.len), as: UTF8.self)
    }

    private static func object(_ json: String) -> [Any] {
        (try? JSONSerialization.jsonObject(with: Data(json.utf8))) as? [Any] ?? []
    }
}
