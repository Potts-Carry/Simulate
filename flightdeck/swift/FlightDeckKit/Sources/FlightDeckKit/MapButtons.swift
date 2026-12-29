import Foundation
import flightdeck_ffiFFI

/// The buttons that a map shows below the ones that are always there. A flat map with north at the top
/// shows none.
public struct MapButtons: OptionSet, Sendable {
    public let rawValue: UInt32

    public init(rawValue: UInt32) {
        self.rawValue = rawValue
    }

    /// Lays the map flat.
    public static let layFlat = MapButtons(rawValue: FLIGHTDECK_MAP_BUTTON_LAY_FLAT)
    /// Leans the map over.
    public static let lean = MapButtons(rawValue: FLIGHTDECK_MAP_BUTTON_LEAN)
    /// Shows where north is, and turns the map north up.
    public static let compass = MapButtons(rawValue: FLIGHTDECK_MAP_BUTTON_COMPASS)

    /// Degrees that a map leans before it counts as leaning.
    public static let leastLeanDeg = flightdeck_map_least_lean_deg()

    /// The lean after a tap on the button, for a map that leans by `pitchDeg` or is on its way there.
    public static func leanAfterTap(pitchDeg: Double) -> Double { flightdeck_map_lean_after_tap_deg(pitchDeg) }

    /// `pitchDeg` is the lean that the map has or is on its way to, `bearingDeg` the bearing that points up
    /// on the screen now.
    public init(pitchDeg: Double, bearingDeg: Double, zoom: Double, turnsWithAircraft: Bool) {
        self.init(rawValue: flightdeck_map_buttons(pitchDeg, bearingDeg, zoom, turnsWithAircraft))
    }
}
