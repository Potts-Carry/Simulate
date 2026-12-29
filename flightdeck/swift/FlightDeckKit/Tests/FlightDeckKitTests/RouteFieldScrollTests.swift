import FlightDeckKit
import Testing

@Suite("Field of a route that is higher than its page")
struct RouteFieldScrollTests {
    private let row = 45.0

    @Test("A route that fits is shown whole")
    func short() {
        #expect(RouteFieldScroll.height(ofRows: 4 * row, rowHeight: row, page: 540) == 4 * row)
        // The last half row is shown too, instead of a field that scrolls by next to nothing.
        #expect(RouteFieldScroll.height(ofRows: 8 * row, rowHeight: row, page: 540) == 8 * row)
    }

    @Test("A long route leaves room below the field and ends within a row", arguments: [320.0, 420.0, 540.0, 900.0])
    func long(page: Double) {
        let height = RouteFieldScroll.height(ofRows: 40 * row, rowHeight: row, page: page)
        #expect(height + RouteFieldScroll.below < page)
        #expect((height / row).truncatingRemainder(dividingBy: 1) == 0.5)
    }

    @Test("A page with no room keeps rows to drag between, and an unknown page limits nothing")
    func limits() {
        #expect(RouteFieldScroll.height(ofRows: 40 * row, rowHeight: row, page: 100) == 2.5 * row)
        #expect(RouteFieldScroll.height(ofRows: 40 * row, rowHeight: row, page: 0) == 40 * row)
    }

    @Test("The page moves only as far as what is below the field needs")
    func onPage() {
        #expect(RouteFieldScroll.topOnPage(field: 40 ... 200, page: 320, room: RouteFieldScroll.below) == nil)
        #expect(RouteFieldScroll.topOnPage(field: 140 ... 300, page: 320, room: 0) == nil)
        let top = RouteFieldScroll.topOnPage(field: 140 ... 300, page: 320, room: RouteFieldScroll.below)
        #expect(top == 320 - RouteFieldScroll.below - 160)
    }

    @Test("What can be done with a selected point is seen above the keyboard of the iPhone Duo")
    func selection() throws {
        let page = 323.0
        let height = RouteFieldScroll.height(ofRows: 12 * row, rowHeight: row, page: page)
        let room = RouteFieldScroll.belowSelection
        let top = try #require(RouteFieldScroll.topOnPage(field: 56 ... 56 + height, page: page, room: room))
        #expect(top + height + room <= page)
        #expect(top > -row / 2)
    }

    @Test("A change in the middle of a long route is found, also when a point is only taken out")
    func change() {
        let route = ["KSBA", "RZS", "KSMX", "KSNS"]
        #expect(RouteFieldScroll.firstChange(from: route, to: route) == nil)
        #expect(RouteFieldScroll.firstChange(from: route, to: ["KSBA", "KSMX", "KSNS"]) == 1)
        #expect(RouteFieldScroll.firstChange(from: route, to: ["KSBA", "RZS", "GVO", "KSMX", "KSNS"]) == 2)
        #expect(RouteFieldScroll.firstChange(from: route, to: ["KSBA", "RZS", "KSMX"]) == 3)
        #expect(RouteFieldScroll.firstChange(from: route, to: []) == 0)
    }

    @Test("A row comes into view by the shortest way, with a part of its neighbours")
    func showing() {
        func offset(_ index: Double, from start: Double) -> Double {
            RouteFieldScroll.offset(
                showing: index * row ... (index + 1) * row, from: start, height: 3.5 * row, total: 12 * row
            )
        }
        #expect(offset(1, from: 0) == 0)
        #expect(offset(5, from: 0) == 6.5 * row - 3.5 * row)
        #expect(offset(5, from: 8 * row) == 4.5 * row)
        #expect(offset(11, from: 0) == 12 * row - 3.5 * row)
        #expect(offset(0, from: 8 * row) == 0)
    }

    @Test("Only a point held at an edge moves the rows, and faster the nearer it is")
    func speed() {
        let seen = 100.0 ... 300.0
        #expect(RouteFieldScroll.speed(finger: 200, seen: seen) == 0)
        let near = RouteFieldScroll.speed(finger: 270, seen: seen)
        let far = RouteFieldScroll.speed(finger: 295, seen: seen)
        #expect(near > 0 && far > near)
        #expect(RouteFieldScroll.speed(finger: 105, seen: seen) == -far)
        // Beyond the edge, as on the keyboard, it goes on.
        #expect(RouteFieldScroll.speed(finger: 500, seen: seen) >= far)
        #expect(RouteFieldScroll.speed(finger: 100, seen: 100 ... 100) == 0)
    }

    @Test("The page moves until the field is seen, then the rows, and nothing beyond the last")
    func division() {
        let hidden = RouteFieldScroll.Hidden(pageAbove: 0, pageBelow: 4, rowsAbove: 30, rowsBelow: 5)
        #expect(RouteFieldScroll.move(by: 3, hidden: hidden) == .init(page: 3, rows: 0))
        #expect(RouteFieldScroll.move(by: 6, hidden: hidden) == .init(page: 4, rows: 2))
        #expect(RouteFieldScroll.move(by: 60, hidden: hidden) == .init(page: 4, rows: 5))
        #expect(RouteFieldScroll.move(by: -8, hidden: hidden) == .init(page: 0, rows: -8))
    }
}
