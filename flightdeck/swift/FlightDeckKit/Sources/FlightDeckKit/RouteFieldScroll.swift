/// How the field that holds the points of a route behaves once the route is higher than its page has room for.
public enum RouteFieldScroll {
    /// Of the page, for the heading of the field, which holds undo.
    private static let heading = 56.0
    /// Of the page, for the first things found for what is typed, or known about the selected point.
    public static let below = 104.0
    /// With fewer rows a point could hardly be dragged from one to the next.
    private static let fewestRows = 2.5

    /// The height of the field on a page of which `page` is seen.
    ///
    /// A field that does not show all rows ends in the middle of one, which tells that there are more.
    public static func height(ofRows total: Double, rowHeight: Double, page: Double) -> Double {
        guard rowHeight > 0, page > 0 else { return total }
        let rows = ((page - heading - below) / rowHeight - 0.5).rounded(.down) + 0.5
        let highest = max(rows, fewestRows) * rowHeight
        // Half a row is less than what scrolling for it would cost.
        return total <= highest + rowHeight / 2 ? total : highest
    }

    /// Of the page, for what is known about the selected point, down to what can be done with it.
    public static let belowSelection = 184.0
    /// Of the field, what may leave the page for that. The rows still seen include the one of the point.
    private static let hidden = 20.0

    /// Where the top of the field has to stand on its page for what is below it to be seen. Nil while it is seen.
    public static func topOnPage(field: ClosedRange<Double>, page: Double, room: Double) -> Double? {
        guard page > 0, room > 0, field.upperBound + room > page else { return nil }
        return max(page - room - (field.upperBound - field.lowerBound), -hidden)
    }

    /// The first place at which a route differs from what it was. Nil for the same points.
    public static func firstChange(from old: [String], to new: [String]) -> Int? {
        let same = zip(old, new).prefix { $0 == $1 }.count
        return same == old.count && same == new.count ? nil : same
    }

    /// The nearest scroll position that shows a row with half of its neighbours.
    public static func offset(
        showing row: ClosedRange<Double>, from offset: Double, height: Double, total: Double
    ) -> Double {
        let last = max(total - height, 0)
        let size = row.upperBound - row.lowerBound
        let margin = min(size / 2, max((height - size) / 2, 0))
        let highest = row.lowerBound - margin
        let lowest = row.upperBound + margin - height
        return min(max(min(max(offset, lowest), highest), 0), last)
    }

    /// Points per second that the rows move under a held point, negative towards the first row.
    ///
    /// - Parameters:
    ///   - finger: Height of the finger. It may be outside of what is seen.
    ///   - seen: The part of the field that is seen.
    public static func speed(finger: Double, seen: ClosedRange<Double>) -> Double {
        let zone = min(edge, (seen.upperBound - seen.lowerBound) / 4)
        guard zone > 0 else { return 0 }
        let above = min((seen.lowerBound + zone - finger) / zone, 1)
        if above > 0 { return -speed(atDepth: above) }
        let below = min((finger - seen.upperBound + zone) / zone, 1)
        return below > 0 ? speed(atDepth: below) : 0
    }

    private static let edge = 36.0

    /// Slow enough at first to stop at a row, and fast at the edge itself.
    private static func speed(atDepth depth: Double) -> Double { 60 + 360 * depth * depth }

    /// What a held point can still bring into view.
    public struct Hidden: Equatable, Sendable {
        /// Height of the field that its page has scrolled off or not reached.
        public var pageAbove: Double
        public var pageBelow: Double
        /// Height of the rows that the field itself has scrolled off or not reached.
        public var rowsAbove: Double
        public var rowsBelow: Double

        public init(pageAbove: Double, pageBelow: Double, rowsAbove: Double, rowsBelow: Double) {
            self.pageAbove = pageAbove
            self.pageBelow = pageBelow
            self.rowsAbove = rowsAbove
            self.rowsBelow = rowsBelow
        }
    }

    /// How far the page and the rows move.
    public struct Step: Equatable, Sendable {
        public var page: Double
        public var rows: Double

        public init(page: Double, rows: Double) {
            self.page = page
            self.rows = rows
        }
    }

    /// Divides a movement between the page and the field. The page goes first, so that all of the field is seen,
    /// and never further than that: a held point has no business in the rest of the page.
    public static func move(by distance: Double, hidden: Hidden) -> Step {
        let isUp = distance < 0
        let page = min(abs(distance), max(isUp ? hidden.pageAbove : hidden.pageBelow, 0))
        let rows = min(abs(distance) - page, max(isUp ? hidden.rowsAbove : hidden.rowsBelow, 0))
        return isUp ? Step(page: -page, rows: -rows) : Step(page: page, rows: rows)
    }
}
