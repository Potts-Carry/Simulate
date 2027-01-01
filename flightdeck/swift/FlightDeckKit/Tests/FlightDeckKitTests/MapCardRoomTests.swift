import CoreGraphics
import Testing
@testable import FlightDeckKit

@Suite("Room for a card on the map")
struct MapCardRoomTests {
    /// The iPhone Duo unfolded with a card at the left and the map buttons at the right.
    private let beside = MapOpening(width: 951, height: 669, cover: MapCover(top: 100, left: 408, bottom: 34, right: 72))
    /// The same phone folded, with the card at the bottom.
    private let above = MapOpening(width: 466, height: 678, cover: MapCover(top: 100, bottom: 280, right: 72))

    @Test("A place counts as seen only when nothing covers it, its sign or its name")
    func placeIsSeen() {
        #expect(beside.shows(CGPoint(x: beside.free.midX, y: beside.free.midY)))
        #expect(!beside.shows(CGPoint(x: 951 / 2 - 100, y: 330)))
        #expect(!beside.shows(CGPoint(x: 415, y: 330)))
        #expect(!beside.shows(CGPoint(x: 920, y: 330)))
        #expect(!beside.shows(CGPoint(x: 600, y: 120)))
        #expect(above.shows(CGPoint(x: 200, y: 340)))
        // The sign would stand above the card and its name below the edge of it.
        #expect(!above.shows(CGPoint(x: 200, y: 370)))
        #expect(!above.shows(CGPoint(x: 200, y: 600)))
    }

    @Test("A place is seen beside a card that does not reach across the map")
    func placeIsSeenBesidesACard() {
        let page = MapOpening(width: 1_194, height: 834, cover: MapCover(top: 118, bottom: 20))
        let card = CGRect(x: 245, y: 400, width: 704, height: 434)
        #expect(page.shows(CGPoint(x: 120, y: 700), besides: card))
        #expect(!page.shows(CGPoint(x: 600, y: 700), besides: card))
        #expect(!page.shows(CGPoint(x: 600, y: 370), besides: card))
        #expect(page.shows(CGPoint(x: 600, y: 350), besides: card))
    }

    @Test("Nothing is seen of a map that is covered from edge to edge")
    func coveredMap() {
        let covered = MapOpening(width: 466, height: 678, cover: MapCover(top: 100, bottom: 600))
        #expect(covered.free.height == 0)
        #expect(!covered.shows(CGPoint(x: 233, y: 100)))
    }

    @Test("A card from below leaves more than half of the map", arguments: [678.0, 834, 874, 1_194])
    func leavesTheMap(height: Double) {
        let card = MapCardHeight.short(inWindowOf: height, safeBottom: 34) + 34
        #expect(card < height / 2)
        #expect(card <= 434)
    }

    @Test("A card from below stands clear of the map buttons")
    func staysBelowTheButtons() {
        let buttonsBottom = 382.0
        let card = MapCardHeight.short(inWindowOf: 678, safeBottom: 34, buttonsBottom: buttonsBottom)
        #expect(678 - 34 - card >= buttonsBottom + 8)
        #expect(card >= 200)
    }

    @Test("A card is never too low for a name and a line about it")
    func isNeverTooLow() {
        #expect(MapCardHeight.short(inWindowOf: 400, safeBottom: 21) == 200)
        #expect(MapCardHeight.short(inWindowOf: 678, safeBottom: 34, buttonsBottom: 640) == 200)
    }

    @Test("Above a keyboard a card gives its room to the map only where that shows a leg", arguments: [
        // iPhone Duo folded and in one half of the unfolded screen, a phone, an iPad on its side and upright.
        (678.0, 336.0, 128.0, false), (669, 314, 128, false), (874, 336, 158, false), (834, 420, 128, false),
        (1_210, 400, 128, true),
    ])
    func roomAboveAKeyboard(height: Double, keyboard: Double, top: Double, isEnough: Bool) {
        let short = MapCardHeight.short(inWindowOf: height, safeBottom: 34)
        #expect(MapCardHeight.leavesMap(inWindowOf: height, short: short, keyboard: keyboard, top: top) == isEnough)
    }
}
