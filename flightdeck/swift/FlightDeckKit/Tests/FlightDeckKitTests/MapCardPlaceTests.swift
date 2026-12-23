import CoreGraphics
import Testing
@testable import FlightDeckKit

@Suite("Place of a card on the map")
struct MapCardPlaceTests {
    /// A tablet on its side, with a bar of guidance above the dock.
    private let tablet = CGRect(x: 14, y: 82, width: 1_288, height: 645)
    private let phone = CGRect(x: 14, y: 110, width: 365, height: 590)

    @Test("A card never reaches under the controls, wherever the spot is", arguments: [
        CGPoint(x: 330, y: 640), CGPoint(x: 330, y: 900), CGPoint(x: 1_290, y: 20), CGPoint(x: 0, y: 0),
    ])
    func staysInTheFreePart(spot: CGPoint) {
        #expect(tablet.contains(MapCardPlace(spot: spot, free: tablet).frame))
        #expect(phone.contains(MapCardPlace(spot: spot, free: phone).frame))
    }

    @Test("A wide map keeps the spot in sight, with the card on the side that has more room")
    func besideTheSpot() {
        let left = CGPoint(x: 300, y: 400), right = CGPoint(x: 1_000, y: 400)
        let onRight = MapCardPlace(spot: left, free: tablet), onLeft = MapCardPlace(spot: right, free: tablet)
        #expect(onRight.side == .beside && onRight.frame.minX > left.x)
        #expect(onLeft.side == .beside && onLeft.frame.maxX < right.x)
    }

    @Test("A narrow map puts the card above or below the spot, whichever has more room")
    func aboveOrBelow() {
        let high = CGPoint(x: 200, y: 200), low = CGPoint(x: 200, y: 600)
        let below = MapCardPlace(spot: high, free: phone), above = MapCardPlace(spot: low, free: phone)
        #expect(below.side == .below && below.frame.minY > high.y)
        #expect(above.side == .above && above.frame.maxY < low.y)
    }

    @Test("A card keeps a size that can be read when almost nothing is free")
    func leastSize() {
        let place = MapCardPlace(spot: CGPoint(x: 100, y: 100), free: CGRect(x: 0, y: 60, width: 200, height: 40))
        #expect(place.frame.width == 260)
        #expect(place.frame.height == 160)
        #expect(place.frame.minY == 60)
    }
}
