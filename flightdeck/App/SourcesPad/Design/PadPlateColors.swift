import SwiftUI

extension Color {
    /// Around a plate, close to its paper, so that the page has no hard edge.
    static func padPaper(isDark: Bool) -> Color { isDark ? .black : Color(white: 0.94) }
}
