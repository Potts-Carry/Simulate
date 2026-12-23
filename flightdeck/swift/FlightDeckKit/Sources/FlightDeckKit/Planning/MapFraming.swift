import Foundation

/// Where the map camera goes to show some places at once, looking straight down with north up.
public struct MapFraming: Equatable, Sendable {
    public let latitudeDeg: Double
    public let longitudeDeg: Double
    public let zoom: Double

    /// Side of the whole world on the map at zoom 0, in points.
    private static let worldSide = 512.0
    /// Part of the free map that the places fill, which leaves room for their names.
    private static let fill = 0.6
    /// Closer than this a single airport fills the map and nothing around it is seen.
    private static let closest = 11.0
    private static let farthest = 1.5

    /// - Parameters:
    ///   - width: Width of the map in points.
    ///   - height: Height of the map in points.
    ///   - coveredBottom: Points at the bottom of the map that a sheet covers.
    /// - Returns: `nil` without places or without free map to show them on.
    public init?(
        places: [(latitudeDeg: Double, longitudeDeg: Double)], width: Double, height: Double,
        coveredBottom: Double = 0
    ) {
        let freeHeight = height - coveredBottom
        guard let first = places.first, width > 0, freeHeight > 0 else { return nil }
        // Offsets from the first place, so that a route across 180° stays in one piece.
        let x = places.map { place -> Double in
            let offset = (place.longitudeDeg - first.longitudeDeg).remainder(dividingBy: 360)
            return (first.longitudeDeg + offset) / 360
        }
        let y = places.map { Self.north(ofLatitude: $0.latitudeDeg) }
        guard let west = x.min(), let east = x.max(), let south = y.min(), let north = y.max() else { return nil }

        let scale = min(
            width * Self.fill / max(east - west, 1e-9), freeHeight * Self.fill / max(north - south, 1e-9)
        )
        let zoom = min(max(log2(scale / Self.worldSide), Self.farthest), Self.closest)
        // The free part of the map is above the sheet, so its middle is above the middle of the camera.
        let shift = coveredBottom / 2 / (Self.worldSide * pow(2, zoom))
        self.zoom = zoom
        latitudeDeg = Self.latitude(ofNorth: (south + north) / 2 - shift)
        longitudeDeg = ((west + east) / 2 * 360).remainder(dividingBy: 360)
    }

    /// Web Mercator northing as a part of the world's side.
    private static func north(ofLatitude degrees: Double) -> Double {
        let latitude = min(max(degrees, -85), 85) * .pi / 180
        return log(tan(.pi / 4 + latitude / 2)) / (2 * .pi)
    }

    private static func latitude(ofNorth north: Double) -> Double {
        (2 * atan(exp(north * 2 * .pi)) - .pi / 2) * 180 / .pi
    }
}
