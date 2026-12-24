import Foundation
import Testing
@testable import FlightDeckKit

@Suite("SVS terrain color ramp")
struct SvsTerrainColorRampTests {
    /// Elevations at which `expression` has `color`.
    private func elevations(of color: String, in expression: [Any]) -> [Double] {
        zip(expression.dropFirst(3), expression.dropFirst(4)).compactMap { elevation, next in
            next as? String == color ? (elevation as? NSNumber)?.doubleValue : nil
        }
    }

    @Test("Caution starts 1,000 ft and warning 100 ft below the aircraft, on terrain and buildings")
    func hazardsBelowTheAircraft() throws {
        let terrain = [SvsTerrainColorMode.reliefTaws, .relativeTaws, .mapChart].map {
            SvsTerrainColorRamp.maplibreExpressionObject(
                mode: $0, ownshipAltitudeMslM: 914.4, ownshipGroundElevationM: 0.0
            )
        }
        let buildings = SvsTerrainColorRamp.buildingExpressionObject(
            ownshipAltitudeMslM: 914.4, ownshipGroundElevationM: nil
        )
        for expression in terrain + [buildings] {
            #expect(expression.first as? String == "interpolate")
            #expect(expression[2] as? [String] == ["elevation"])
            // 3,000 ft is 914.4 m, which rounds to 915 m.
            let caution = try #require(elevations(of: "#d99b18", in: expression).first)
            let warning = try #require(elevations(of: "#dc2626", in: expression).first)
            #expect(abs(caution - (915.0 - 304.8)) < 1.0)
            #expect(abs(warning - (915.0 - 30.48)) < 1.0)
        }
        #expect(!SvsTerrainColorRamp.isGroundInhibited(ownshipAltitudeMslM: 914.4, ownshipGroundElevationM: 0.0))
    }

    @Test("A runway is not a hazard to an aircraft on it, unless its elevation is unknown")
    func groundInhibit() throws {
        #expect(SvsTerrainColorRamp.isGroundInhibited(ownshipAltitudeMslM: 1.5, ownshipGroundElevationM: 0.0))
        #expect(!SvsTerrainColorRamp.isGroundInhibited(ownshipAltitudeMslM: 1.5, ownshipGroundElevationM: nil))
        let onRunway = SvsTerrainColorRamp.maplibreExpressionObject(
            mode: .reliefTaws, ownshipAltitudeMslM: 1.5, ownshipGroundElevationM: 0.0
        )
        let caution = try #require(elevations(of: "#d99b18", in: onRunway).first)
        #expect(caution > 45.0)
    }
}
