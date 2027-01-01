import FlightDeckKit
import Testing

@Suite("Margins of the controls over the map")
struct MapControlMarginTests {
    /// From the edge of the window to a control.
    private func distance(safeArea: Double, barPlace: Double? = nil) -> Double {
        safeArea + MapControlMargin.insideSafeArea(safeArea, barPlace: barPlace)
    }

    @Test("Controls stand where the system puts bars on the unfolded iPhone Duo, 24 points from every edge")
    func whereTheSystemPutsBars() {
        #expect(distance(safeArea: 0, barPlace: 24) == 24)
        #expect(distance(safeArea: 34, barPlace: 24) == 24)
    }

    @Test("An iPad that has no bar at an edge gets the margin of Apple Maps")
    func whereThereIsNoBar() {
        #expect(distance(safeArea: 0, barPlace: 0) == 16)
        #expect(distance(safeArea: 32, barPlace: 32) == 32)
        #expect(distance(safeArea: 20, barPlace: 20) == 20)
    }

    @Test("The margin is never added to the safe area", arguments: [0.0, 8, 20, 34, 62])
    func largerOfBoth(safeArea: Double) {
        #expect(distance(safeArea: safeArea) == max(safeArea, MapControlMargin.standard))
    }
}
