import Foundation

/// Reads the ground along a route from the elevation tiles, whatever the map is showing.
struct RouteTerrain: Sendable {
    struct Point: Equatable, Sendable {
        let distanceNm: Double
        let latitudeDeg: Double
        let longitudeDeg: Double
    }

    struct Tile: Hashable, Sendable {
        let z: Int
        let x: Int
        let y: Int
    }

    /// Ground this far to either side counts, because aircraft do not fly the drawn line exactly.
    static let halfWidthNm = 1.0
    private static let maxTiles = 48
    private static let metresToFeet = 3.280_84

    /// Terrarium tile bytes, from a pack or the network.
    let tileData: @Sendable (Tile) async -> Data?

    /// Highest ground within ``halfWidthNm`` of each point. Points without elevation data are left
    /// out, so a gap reads as unknown and not as sea level.
    func highest(along points: [Point]) async -> [PlanTerrainSample] {
        guard points.count >= 2, let zoom = Self.zoom(for: points) else { return [] }
        let probes = points.indices.map { Self.probes(at: $0, of: points) }
        let tiles = Set(probes.joined().map { Self.locate($0.0, $0.1, zoom: zoom).tile })
        let grids = await withTaskGroup(of: (Tile, TerrainElevationGrid?).self) { group in
            for tile in tiles {
                group.addTask { (tile, await tileData(tile).flatMap(TerrainElevationGrid.init(terrariumImage:))) }
            }
            return await group.reduce(into: [Tile: TerrainElevationGrid]()) { $0[$1.0] = $1.1 }
        }
        return zip(points, probes).compactMap { point, places in
            let heights = places.compactMap { place -> Double? in
                let (tile, column, row) = Self.locate(place.0, place.1, zoom: zoom)
                return grids[tile]?.metre(column: column, row: row)
            }
            return heights.max().map {
                PlanTerrainSample(distanceNm: point.distanceNm, elevationFt: $0 * Self.metresToFeet)
            }
        }
    }

    /// Most detailed zoom that needs no more than ``maxTiles`` tiles.
    static func zoom(for points: [Point]) -> Int? {
        (6...10).reversed().first { zoom in
            Set(points.map { locate($0.latitudeDeg, $0.longitudeDeg, zoom: zoom).tile }).count <= maxTiles
        }
    }

    /// Places to look at around a point: across the course, and halfway to the next point.
    private static func probes(at index: Int, of points: [Point]) -> [(Double, Double)] {
        let here = points[index]
        let next = points[min(index + 1, points.count - 1)]
        let previous = points[max(index - 1, 0)]
        let cosLat = max(cos(here.latitudeDeg * .pi / 180), 0.05)
        let north = next.latitudeDeg - previous.latitudeDeg
        let east = (next.longitudeDeg - previous.longitudeDeg) * cosLat
        let length = max((north * north + east * east).squareRoot(), 1e-9)
        let middle = ((here.latitudeDeg + next.latitudeDeg) / 2, (here.longitudeDeg + next.longitudeDeg) / 2)
        return [(here.latitudeDeg, here.longitudeDeg), middle].flatMap { centre in
            stride(from: -halfWidthNm, through: halfWidthNm, by: halfWidthNm / 3).map { offsetNm in
                let offsetDeg = offsetNm / 60
                return (centre.0 - east / length * offsetDeg, centre.1 + north / length * offsetDeg / cosLat)
            }
        }
    }

    /// The tile holding a position and the position inside it, `0..<1` from its north-west corner.
    static func locate(_ latitudeDeg: Double, _ longitudeDeg: Double, zoom: Int) -> (tile: Tile, column: Double, row: Double) {
        let count = Double(1 << zoom)
        let latitude = min(max(latitudeDeg, -85.05), 85.05) * .pi / 180
        let x = min(max((longitudeDeg + 180) / 360 * count, 0), count - 1e-9)
        let y = min(max((1 - log(tan(latitude) + 1 / cos(latitude)) / .pi) / 2 * count, 0), count - 1e-9)
        return (Tile(z: zoom, x: Int(x), y: Int(y)), x - x.rounded(.down), y - y.rounded(.down))
    }
}

extension TerrainElevationGrid {
    /// Elevation at a position inside the tile, `0..<1` from its north-west corner.
    func metre(column: Double, row: Double) -> Double? {
        let index = min(Int(row * Double(height)), height - 1) * width + min(Int(column * Double(width)), width - 1)
        return metres.indices.contains(index) ? Double(metres[index]) : nil
    }
}

extension AeroChartTileProxy {
    /// Elevation tile bytes: an installed pack, then the online source, then an upsampled pack tile.
    func terrainTileData(_ tile: RouteTerrain.Tile) async -> Data? {
        if let held = terrainTiles.tileData(z: tile.z, x: tile.x, y: tile.y) { return held }
        if isNetworkReachable, tile.z <= TerrainTiles.onlineMaxZoom,
           let url = TerrainTiles.onlineUrl(z: tile.z, x: tile.x, y: tile.y),
           let (data, response) = try? await urlSession.data(from: url),
           (response as? HTTPURLResponse)?.statusCode == 200, !data.isEmpty {
            return data
        }
        return terrainTiles.upsampledTile(z: tile.z, x: tile.x, y: tile.y)
    }
}
