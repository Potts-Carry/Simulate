import SwiftUI

/// A card about one spot of the map, placed so that the spot stays visible where there is room.
struct PadMapCard<Content: View>: View {
    let spot: CGPoint
    let viewport: CGSize
    @ViewBuilder let content: Content

    @Environment(\.padLayoutContext) private var layout

    var body: some View {
        let place = PadMapCardPlace(spot: spot, viewport: viewport, layout: layout)
        content
            .frame(width: place.frame.width)
            .padFloatingPanel()
            // Larger text would leave no room for the map, and the same facts are in the details.
            .dynamicTypeSize(...DynamicTypeSize.accessibility1)
            .frame(width: place.frame.width, height: place.frame.height, alignment: place.alignment)
            .position(x: place.frame.midX, y: place.frame.midY)
    }
}

/// The room a card may take, and the side of it that touches the spot.
struct PadMapCardPlace {
    let frame: CGRect
    let alignment: Alignment

    private static let largest = CGSize(width: 380, height: 520)
    private static let sideMargin: CGFloat = 14
    private static let gap: CGFloat = 30

    init(spot: CGPoint, viewport: CGSize, layout: PadLayoutContext) {
        let safe = layout.safeAreaInsets
        let isShort = layout.isShortHeight
        let left = max(Self.sideMargin, safe.leading)
        let right = viewport.width - max(Self.sideMargin, safe.trailing)
        // The controls at the top and bottom of the map stay free.
        let top = max(safe.top + (isShort ? 52 : 62), isShort ? 56 : 74)
        let bottom = viewport.height
            - max(safe.bottom + (isShort ? 62 : layout.isCompact ? 96 : 76), isShort ? 66 : 88)
        var size = CGSize(
            width: min(Self.largest.width, max(right - left, 260)),
            height: min(Self.largest.height, max(bottom - top, 160))
        )
        func clamped(_ value: CGFloat, _ low: CGFloat, _ high: CGFloat) -> CGFloat { min(max(value, low), max(high, low)) }

        let origin: CGPoint
        if right - left >= size.width + 100 {
            // Slightly past the middle, so that a spot in the middle keeps the card on the usual side.
            let x = spot.x > viewport.width * 0.52 ? spot.x - Self.gap - size.width : spot.x + Self.gap
            origin = CGPoint(x: x, y: spot.y - size.height / 2)
            alignment = .center
        } else {
            let above = spot.y - Self.gap - top
            let below = bottom - spot.y - Self.gap
            let isAbove = above > below
            // Lower rather than over the spot. The card scrolls, but not in less than this.
            size.height = min(size.height, max(above, below, 280))
            origin = CGPoint(x: left, y: isAbove ? spot.y - Self.gap - size.height : spot.y + Self.gap)
            alignment = isAbove ? .bottom : .top
        }
        frame = CGRect(
            x: clamped(origin.x, left, right - size.width), y: clamped(origin.y, top, bottom - size.height),
            width: size.width, height: size.height
        )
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
