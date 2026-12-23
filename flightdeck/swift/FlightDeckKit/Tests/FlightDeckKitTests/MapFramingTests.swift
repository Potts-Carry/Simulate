import FlightDeckKit
import Foundation
import Testing

@Suite("Map framing")
struct MapFramingTests {
    /// Position of a place on the map in points from its top left corner.
    private static func position(
        latitudeDeg: Double, longitudeDeg: Double, framing: MapFraming, width: Double, height: Double
    ) -> (x: Double, y: Double) {
        let side = 512 * pow(2, framing.zoom)
        let north = { (degrees: Double) in log(tan(.pi / 4 + degrees * .pi / 360)) / (2 * .pi) }
        let east = (longitudeDeg - framing.longitudeDeg).remainder(dividingBy: 360) / 360
        return (width / 2 + east * side, height / 2 - (north(latitudeDeg) - north(framing.latitudeDeg)) * side)
    }

    @Test("A route is centred on the part of the map that the sheet leaves free")
    func freePart() throws {
        let newark = (latitudeDeg: 40.6925, longitudeDeg: -74.1687)
        let boston = (latitudeDeg: 42.3629, longitudeDeg: -71.0064)
        let framing = try #require(MapFraming(places: [newark, boston], width: 800, height: 1200, coveredBottom: 400))
        let ends = [newark, boston].map {
            Self.position(
                latitudeDeg: $0.latitudeDeg, longitudeDeg: $0.longitudeDeg, framing: framing, width: 800, height: 1200
            )
        }
        #expect(abs((ends[0].x + ends[1].x) / 2 - 400) < 0.01)
        #expect(abs((ends[0].y + ends[1].y) / 2 - 400) < 0.01)
        #expect(abs(ends[1].x - ends[0].x - 480) < 0.01)
        #expect(ends.allSatisfy { (0...800).contains($0.x) && (0...800).contains($0.y) })
    }

    @Test("A route across 180° is shown over the Pacific, not around the world")
    func acrossTheDateLine() throws {
        let framing = try #require(MapFraming(
            places: [(latitudeDeg: 52, longitudeDeg: 174), (latitudeDeg: 52, longitudeDeg: -174)], width: 800, height: 800
        ))
        #expect(abs(abs(framing.longitudeDeg) - 180) < 1e-9)
        #expect(framing.zoom > 4)
    }

    @Test("One place is shown with its surroundings, and nothing gives no camera")
    func limits() {
        #expect(MapFraming(places: [(latitudeDeg: 40, longitudeDeg: -74)], width: 800, height: 800)?.zoom == 11)
        #expect(MapFraming(places: [], width: 800, height: 800) == nil)
        #expect(MapFraming(places: [(latitudeDeg: 40, longitudeDeg: -74)], width: 800, height: 800, coveredBottom: 900) == nil)
    }
}
