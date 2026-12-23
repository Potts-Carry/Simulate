import Foundation
import Testing
@testable import FlightDeckKit

@Suite("Ground along the route")
struct RouteTerrainTests {
    private static let ground = 100.0
    private static let peak = 1_000.0
    private static let feet = 3.280_84

    /// Flat ground with a round peak of 0.3 NM radius.
    private static func terrain(peakAt latitude: Double, _ longitude: Double, missing: Bool = false) -> RouteTerrain {
        RouteTerrain { tile in
            if missing, tile == RouteTerrain.locate(latitude, longitude, zoom: tile.z).tile { return nil }
            let side = 256
            let count = Double(1 << tile.z)
            let metres = (0..<side * side).map { index -> Float in
                let column = (Double(index % side) + 0.5) / Double(side)
                let row = (Double(index / side) + 0.5) / Double(side)
                let longitudeDeg = (Double(tile.x) + column) / count * 360 - 180
                let latitudeDeg = atan(sinh(.pi * (1 - 2 * (Double(tile.y) + row) / count))) * 180 / .pi
                let north = (latitudeDeg - latitude) * 60
                let east = (longitudeDeg - longitude) * 60 * cos(latitude * .pi / 180)
                return Float((north * north + east * east).squareRoot() < 0.3 ? peak : ground)
            }
            return TerrainElevationGrid(width: side, height: side, metres: metres).terrariumPng()
        }
    }

    /// 60 NM due north.
    private static let points = RouteTerrain.points(along: [
        PlanFix(ident: "A", latitudeDeg: 40, longitudeDeg: -75), PlanFix(ident: "B", latitudeDeg: 41, longitudeDeg: -75),
    ])

    private static func highest(_ samples: [PlanTerrainSample]) -> (path: Double, corridor: Double) {
        (samples.map(\.elevationFt).max() ?? 0, samples.map(\.corridorFt).max() ?? 0)
    }

    @Test("A peak beside the path counts for the corridor that holds it, and not for the path")
    func beside() async {
        let threeWest = -75 - 3 / 60 / cos(40.5 * .pi / 180)
        let terrain = Self.terrain(peakAt: 40.5, threeWest)
        let wide = Self.highest(await terrain.highest(along: Self.points, corridorHalfWidthNm: 4))
        #expect(abs(wide.path - Self.ground * Self.feet) < 1)
        #expect(abs(wide.corridor - Self.peak * Self.feet) < 1)
        let narrow = Self.highest(await terrain.highest(along: Self.points, corridorHalfWidthNm: 2))
        #expect(abs(narrow.corridor - Self.ground * Self.feet) < 1)
    }

    @Test("A peak between two points raises both")
    func between() async throws {
        let index = Self.points.count / 2
        let (low, high) = (Self.points[index], Self.points[index + 1])
        let terrain = Self.terrain(peakAt: (low.latitudeDeg + high.latitudeDeg) / 2, -75)
        let samples = await terrain.highest(along: Self.points, corridorHalfWidthNm: 4)
        #expect(samples.count == Self.points.count)
        for point in [low, high] {
            let sample = try #require(samples.first { $0.distanceNm == point.distanceNm })
            #expect(abs(sample.elevationFt - Self.peak * Self.feet) < 1)
        }
    }

    @Test("Where a tile is missing the ground is unknown, not low")
    func missing() async {
        let terrain = Self.terrain(peakAt: 40.5, -75, missing: true)
        let samples = await terrain.highest(along: Self.points, corridorHalfWidthNm: 4)
        #expect(!samples.isEmpty)
        #expect(samples.count < Self.points.count)
        #expect(!samples.contains { abs($0.distanceNm - 30) < 1 })
    }

    @Test("A long leg is followed along the great circle")
    func greatCircle() throws {
        let fixes = [
            PlanFix(ident: "A", latitudeDeg: 40, longitudeDeg: -80), PlanFix(ident: "B", latitudeDeg: 40, longitudeDeg: -70),
        ]
        let points = RouteTerrain.points(along: fixes)
        let middle = try #require(points.max { $0.latitudeDeg < $1.latitudeDeg })
        // tan(mid latitude) = tan(40°) / cos(5°)
        #expect(abs(middle.latitudeDeg - 40.108) < 0.002)
        #expect(abs(middle.longitudeDeg + 75) < 0.05)
        let length = try #require(points.last?.distanceNm)
        #expect(abs(length - 459.4) < 0.5)
        #expect(zip(points, points.dropFirst()).allSatisfy { $1.distanceNm > $0.distanceNm })
    }

    @Test("The chosen corridor width is remembered, and a width that is not offered is not")
    func width() throws {
        let name = UUID().uuidString
        let defaults = try #require(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        #expect(PlanCorridor.savedWidthNm(in: defaults) == PlanCorridor.standardWidthNm)
        PlanCorridor.save(widthNm: 12, in: defaults)
        #expect(PlanCorridor.savedWidthNm(in: defaults) == 12)
        PlanCorridor.save(widthNm: 7, in: defaults)
        #expect(PlanCorridor.savedWidthNm(in: defaults) == PlanCorridor.standardWidthNm)
    }
}
