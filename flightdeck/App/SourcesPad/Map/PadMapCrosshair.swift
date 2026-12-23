import SwiftUI

/// Marks the spot of the map that a card is about. The dark edge keeps it visible over any chart.
struct PadMapCrosshair: View {
    private struct Lines: Shape {
        func path(in rect: CGRect) -> Path {
            var path = Path()
            let middle = CGPoint(x: rect.midX, y: rect.midY)
            path.addEllipse(in: rect.insetBy(dx: 7, dy: 7))
            for (x, y) in [(-1.0, 0.0), (1, 0), (0, -1), (0, 1)] {
                path.move(to: CGPoint(x: middle.x + x * 7, y: middle.y + y * 7))
                path.addLine(to: CGPoint(x: middle.x + x * 21, y: middle.y + y * 21))
            }
            return path
        }
    }

    var body: some View {
        ZStack {
            Lines().stroke(PadTheme.background, style: StrokeStyle(lineWidth: 4.5, lineCap: .round))
            Lines().stroke(PadTheme.accent, style: StrokeStyle(lineWidth: 2, lineCap: .round))
            Circle().fill(PadTheme.accent).frame(width: 5, height: 5)
        }
        .frame(width: 48, height: 48)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
