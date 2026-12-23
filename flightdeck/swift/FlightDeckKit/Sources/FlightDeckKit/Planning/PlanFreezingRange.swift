import Foundation

extension PlanProfile {
    /// Lowest and highest freezing level along the route, in whole hundreds of feet MSL.
    public struct FreezingRange: Equatable, Sendable {
        public let lowFt: Double
        public let highFt: Double

        /// True when one height says enough. That has to be the lowest: ice can form from there up.
        public var isNarrow: Bool { highFt - lowFt < 300 }
    }

    /// `nil` when the forecast has no freezing level over the route.
    public var freezingRange: FreezingRange? {
        let heights = freezingLevel.map { ($0.altitudeFt / 100).rounded() * 100 }
        guard let low = heights.min(), let high = heights.max() else { return nil }
        return FreezingRange(lowFt: low, highFt: high)
    }
}
