import CoreGraphics

/// Where a card about one spot of the map goes: beside the spot where there is room, else above or
/// below it, and always inside the part of the map that the controls leave free.
public struct MapCardPlace: Equatable, Sendable {
    /// The side of the spot that the card is on.
    public enum Side: Equatable, Sendable {
        case beside, above, below
    }

    /// The most room the card may take, in the coordinates of the map.
    public let frame: CGRect
    public let side: Side

    private static let largest = CGSize(width: 380, height: 520)
    private static let smallest = CGSize(width: 260, height: 160)
    /// The card scrolls, but not in less than this.
    private static let leastBesideSpot: CGFloat = 280
    private static let gap: CGFloat = 30

    /// - Parameters:
    ///   - spot: The place the card is about.
    ///   - free: The part of the map without controls.
    public init(spot: CGPoint, free: CGRect) {
        var size = CGSize(
            width: min(Self.largest.width, max(free.width, Self.smallest.width)),
            height: min(Self.largest.height, max(free.height, Self.smallest.height))
        )
        let origin: CGPoint
        if free.width >= size.width + 100 {
            // Slightly past the middle, so that a spot in the middle keeps the card on the usual side.
            let isLeft = spot.x > free.minX + free.width * 0.52
            origin = CGPoint(
                x: isLeft ? spot.x - Self.gap - size.width : spot.x + Self.gap, y: spot.y - size.height / 2
            )
            side = .beside
        } else {
            let above = spot.y - Self.gap - free.minY
            let below = free.maxY - spot.y - Self.gap
            let isAbove = above > below
            // Lower rather than over the spot.
            size.height = min(size.height, max(above, below, Self.leastBesideSpot))
            origin = CGPoint(x: free.minX, y: isAbove ? spot.y - Self.gap - size.height : spot.y + Self.gap)
            side = isAbove ? .above : .below
        }
        frame = CGRect(
            x: Self.clamped(origin.x, free.minX, free.maxX - size.width),
            y: Self.clamped(origin.y, free.minY, free.maxY - size.height),
            width: size.width, height: size.height
        )
    }

    private static func clamped(_ value: CGFloat, _ low: CGFloat, _ high: CGFloat) -> CGFloat {
        min(max(value, low), max(high, low))
    }
}
