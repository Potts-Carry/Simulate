import FlightDeckKit
import SwiftUI

/// Altitudes a route limit can have, and how they are stepped and typed.
enum PadRouteFeet {
    static let range = 100...60_000

    /// The next full 500 ft, so that a typed altitude such as 1,250 ft leads back to round ones.
    static func stepped(_ feet: Int, by direction: Int) -> Int {
        let step = 500
        let next = direction > 0 ? (feet / step + 1) * step : (feet - 1) / step * step
        return min(max(next, range.lowerBound), range.upperBound)
    }

    /// Altitude in typed text, with or without a separator for thousands. Nil when it cannot be a limit.
    static func feet(typed: String) -> Int? {
        guard let feet = Int(typed.filter { !" ,.".contains($0) }), range.contains(feet) else { return nil }
        return feet
    }
}

/// Square button with a symbol above its name, for the few things done most.
struct PadRouteActionTile: View {
    let title: String
    let symbol: String
    var isDestructive = false
    let action: () -> Void

    var body: some View {
        Button(role: isDestructive ? .destructive : nil, action: action) {
            VStack(spacing: PadStyle.Space.tight) {
                Image(systemName: symbol)
                    .font(.title3)
                    .accessibilityHidden(true)
                Text(title)
                    .font(.padNote)
                    .lineLimit(1)
            }
            .foregroundStyle(PadTheme.accent)
            .padding(.vertical, PadStyle.Space.small)
            .padding(.horizontal, PadStyle.Space.tight)
            .frame(maxWidth: .infinity, minHeight: PadStyle.target + PadStyle.Space.medium)
            .padField()
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
