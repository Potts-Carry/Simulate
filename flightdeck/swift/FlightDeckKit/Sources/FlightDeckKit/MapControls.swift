import Foundation
import flightdeck_ffiFFI

/// How the map goes with the aircraft.
public enum MapFollowMode: UInt32, Sendable {
    /// The map stays where it was put.
    case free = 0
    /// The aircraft stays in the middle, and north at the top.
    case northUp = 1
    /// The aircraft stays in the middle, and its track points up.
    case trackUp = 2

    /// After a tap on the button that finds the aircraft.
    public var afterFollowTap: MapFollowMode {
        MapFollowMode(rawValue: flightdeck_map_follow_after_tap(rawValue)) ?? self
    }

    /// After a tap on the compass.
    public var afterCompassTap: MapFollowMode {
        MapFollowMode(rawValue: flightdeck_map_follow_after_compass_tap(rawValue)) ?? self
    }
}

/// What the map is drawn on. The controls over it look accordingly.
public enum MapGround: UInt32, CaseIterable, Sendable {
    /// The plain dark map.
    case dark = 0
    /// Shaded relief.
    case relief = 1
    /// Pictures from above.
    case photo = 2
    /// A chart as it is printed.
    case chart = 3
    /// Another planet than the Earth.
    case planet = 4
    /// The view from the aircraft.
    case outlook = 5

    /// For the names by which a base surface and a chart are saved with the layers.
    public init(baseSurface: String, chart: String) {
        self = MapGround(rawValue: flightdeck_map_ground(baseSurface, chart)) ?? .dark
    }

    /// How the controls look. `brightness` is how bright the drawn map is where controls stand, from 0 to 1.
    /// While the map is neither light nor dark, they stay as they are `now`.
    public func tone(brightness: Double, now: MapControlsTone) -> MapControlsTone {
        MapControlsTone(rawValue: flightdeck_map_controls_tone(rawValue, brightness, now.rawValue)) ?? .shaded
    }
}

/// How all controls over the map look at one time.
public enum MapControlsTone: UInt32, Sendable {
    /// Clear, with white signs, over a map that is dark everywhere.
    case dark = 0
    /// Clear and shaded, with white signs, over a map that has bright places.
    case shaded = 1
    /// Light, with dark signs, over bright paper.
    case light = 2
}
