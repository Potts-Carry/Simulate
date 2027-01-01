import CoreGraphics

extension MapOpening {
    /// The part of the map that nothing covers.
    public var free: CGRect {
        CGRect(
            x: cover.left, y: cover.top, width: max(width - cover.left - cover.right, 0),
            height: max(height - cover.top - cover.bottom, 0)
        )
    }

    /// Whether a selected place at `point` of the map is seen together with its sign and the name below the sign,
    /// also with a card on the map that is not part of the cover.
    public func shows(_ point: CGPoint, besides card: CGRect = .null) -> Bool {
        let mark = CGRect(
            x: point.x - Self.markHalfWidth, y: point.y - Self.markAbove, width: 2 * Self.markHalfWidth,
            height: Self.markAbove + Self.markBelow
        )
        return free.contains(mark) && !mark.intersects(card)
    }

    /// The largest sign reaches 23 pt from its middle, and the line of its name takes 16 pt more. The rest is air.
    private static let markHalfWidth = 28.0
    fileprivate static let markAbove = 28.0
    fileprivate static let markBelow = 44.0
}

/// How high a card over the map stands when it comes up from the bottom.
public enum MapCardHeight {
    /// Low enough that more than half of the map is seen above the card, which has its place in the middle.
    private static let ofWindow = 0.45
    /// Of the plan, which has more to show.
    private static let highest = 400.0
    /// The name of a place and the first thing known about it.
    private static let lowest = 200.0
    /// Between the card and what stands above and below it.
    private static let gap = 8.0

    /// The height above the safe area at the bottom of a window of `height`. A card that takes the whole width
    /// stays below the map buttons, which end at `buttonsBottom`.
    public static func short(inWindowOf height: Double, safeBottom: Double, buttonsBottom: Double? = nil) -> Double {
        let below = buttonsBottom.map { height - $0 - 2 * gap } ?? .infinity
        return max(min(highest, height * ofWindow, below) - safeBottom, lowest)
    }

    /// Whether a card of height `short` can stand on a keyboard with something of the map above it: a leg with
    /// the names of both its ends. Without that, the room is worth more to the card.
    ///
    /// - Parameters:
    ///   - height: Of the window.
    ///   - top: What the controls at the top cover.
    public static func leavesMap(
        inWindowOf height: Double, short: Double, keyboard: Double, top: Double
    ) -> Bool {
        height - top - short - keyboard >= 2 * (MapOpening.markAbove + MapOpening.markBelow)
    }
}
