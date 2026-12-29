import FlightDeckKit
import SwiftUI

/// A card about one spot of the map, placed so that the spot stays visible where there is room.
struct PadMapCard<Content: View>: View {
    let spot: CGPoint
    let viewport: CGSize
    @ViewBuilder let content: Content

    @Environment(\.padLayoutContext) private var layout
    @Environment(\.padCoveredBottom) private var coveredBottom
    @Environment(\.padCoveredLeft) private var coveredLeft

    private static var sideMargin: CGFloat { 14 }

    var body: some View {
        let place = MapCardPlace(spot: spot, free: free)
        content
            .frame(width: place.frame.width)
            .padFloatingPanel()
            // Larger text would leave no room for the map, and the same facts are in the details.
            .dynamicTypeSize(...DynamicTypeSize.accessibility1)
            .frame(width: place.frame.width, height: place.frame.height, alignment: place.side.alignment)
            .position(x: place.frame.midX, y: place.frame.midY)
    }

    /// The map between the controls at its top and what covers its bottom and its left side.
    private var free: CGRect {
        let safe = layout.safeAreaInsets
        let isShort = layout.isShortHeight
        let left = max(Self.sideMargin, safe.leading, coveredLeft + PadStyle.Space.small)
        let top = max(safe.top + (isShort ? 52 : 62), isShort ? 56 : 74)
        let bottom = viewport.height - max(coveredBottom, safe.bottom) - PadStyle.Space.small
        return CGRect(
            x: left, y: top,
            width: max(viewport.width - max(Self.sideMargin, safe.trailing) - left, 0), height: max(bottom - top, 0)
        )
    }
}

private extension MapCardPlace.Side {
    /// Where a card that needs less than its room stands in it: at the spot.
    var alignment: Alignment {
        switch self {
        case .beside: .center
        case .above: .bottom
        case .below: .top
        }
    }
}

/// Top of a card on the map, with the button that closes it. The title marks itself as a header,
/// because the lines around it can hold controls.
struct PadMapCardHeader<Content: View>: View {
    let onClose: () -> Void
    @ViewBuilder let title: Content

    var body: some View {
        HStack(alignment: .top, spacing: PadStyle.Space.small) {
            VStack(alignment: .leading, spacing: 2) { title }
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, PadStyle.Space.medium)
                .accessibilityElement(children: .contain)
            Spacer(minLength: 0)
            PadMapCardButton(symbol: "xmark", label: "Close", action: onClose)
        }
        .padding(.leading, PadStyle.Space.large + PadStyle.Space.medium)
        .padding(.trailing, PadStyle.Space.small)
        .padding(.vertical, PadStyle.Space.small)
    }
}

/// A symbol to tap, for a second thing that a row can do.
struct PadMapCardButton: View {
    let symbol: String
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.padBody)
                .frame(minWidth: PadStyle.target, minHeight: PadStyle.target)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .foregroundStyle(PadTheme.accent)
        .accessibilityLabel(label)
    }
}
