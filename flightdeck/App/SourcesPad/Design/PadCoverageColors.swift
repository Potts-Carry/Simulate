import FlightDeckKit
import Metal
import SwiftUI
import UIKit

/// Colours of the coverage map for its legend. `CoverageMapModel` draws the map with the same ones.
extension CoverageMapState {
    var fill: Color {
        switch self {
        case .available: Color(.sRGB, red: 0.580, green: 0.639, blue: 0.722, opacity: 0.11)
        case .downloading: Color(.sRGB, red: 0.231, green: 0.510, blue: 0.965, opacity: 0.34)
        case .installed: Color(.sRGB, red: 0.133, green: 0.773, blue: 0.369, opacity: 0.34)
        case .failed: Color(.sRGB, red: 0.937, green: 0.267, blue: 0.267, opacity: 0.34)
        }
    }

    var line: Color {
        switch self {
        case .available: Color(.sRGB, red: 0.796, green: 0.835, blue: 0.882, opacity: 0.62)
        case .downloading: Color(.sRGB, red: 0.376, green: 0.647, blue: 0.980, opacity: 1)
        case .installed: Color(.sRGB, red: 0.290, green: 0.871, blue: 0.502, opacity: 1)
        case .failed: Color(.sRGB, red: 0.973, green: 0.443, blue: 0.443, opacity: 1)
        }
    }
}

extension Color {
    static let padCoverageSelection = Color(.sRGB, red: 0.980, green: 0.800, blue: 0.082, opacity: 1)
}

extension UIColor {
    /// Around the globe, before and behind the map.
    static let padCoverageGround = UIColor(red: 0.03, green: 0.06, blue: 0.10, alpha: 1.0)
}

extension MTLClearColor {
    static var padCoverageGround: MTLClearColor { MTLClearColor(red: 0.03, green: 0.06, blue: 0.10, alpha: 1.0) }
}
