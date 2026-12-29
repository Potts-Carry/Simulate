import SwiftUI

/// Where a sheet stands on the map.
struct PadSheetOnMap: Equatable {
    /// From the left edge of the window to both sides of the sheet.
    var left: CGFloat = 0
    var right: CGFloat = 0
    /// Height of the keyboard that the sheet stands on, or zero.
    var keyboardHeight: CGFloat = 0
    /// The size of the window around the sheet. The map may still have the size of the window before.
    var window: CGSize?

    var isLaidOut: Bool { window != nil && right > left }
}

extension View {
    /// Leaves a part of the map usable beside or above a sheet about something on the map. The plan and the cards
    /// about places all stand there.
    ///
    /// - Parameters:
    ///   - isBesideMap: Whether the sheet stands at the left of the map, as high as the window, and not below it.
    ///   - shortHeight: The height above which the map is seen.
    func padMapSheetPlace(
        isBesideMap: Bool, shortHeight: CGFloat, isTall: Binding<Bool>, place: Binding<PadSheetOnMap>
    ) -> some View {
        modifier(PadMapSheetPlace(isBesideMap: isBesideMap, shortHeight: shortHeight, isTall: isTall, place: place))
    }
}

/// Keeps the map in sight while the sheet is open and a keyboard is on the screen.
///
/// Above the sheet: one that may be full height is made so by iPadOS as soon as a keyboard comes up, and one
/// that may not stands on the keyboard. iPadOS dims the map meanwhile, and the first tap on it puts the keyboard
/// away. Beside the sheet: it is as high as the window.
private struct PadMapSheetPlace: ViewModifier {
    let isBesideMap: Bool
    let shortHeight: CGFloat
    @Binding var isTall: Bool
    @Binding var place: PadSheetOnMap
    /// The full height comes back only once the keyboard has gone. Offered while the keyboard is still on its
    /// way out, iPadOS takes it at once.
    @State private var isKeyboardOnScreen = false

    /// The bar that a connected keyboard leaves on the screen is lower than this.
    private static let lowestKeyboard: CGFloat = 150

    func body(content: Content) -> some View {
        content
            .presentationDetents(heights, selection: height)
            // The map is neither dimmed nor out of reach.
            .presentationBackgroundInteraction(.enabled(upThrough: isBesideMap ? .large : short))
            .presentationBackground(PadTheme.background.opacity(0.95))
            .presentationDragIndicator(isBesideMap ? .hidden : .visible)
            .preferredColorScheme(.dark)
            .padSheetSide(isBesideMap: isBesideMap)
            .onGeometryChange(for: [CGFloat].self) { sheet in
                let frame = sheet.frame(in: .global)
                return [frame.minX, frame.maxX]
            } action: { sides in
                place.left = sides[0]
                place.right = sides[1]
            }
            .onWindowSizeChange { place.window = $0 }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
                place.keyboardHeight = isBesideMap || !isTall ? Self.keyboardHeight(after: note) : 0
                if place.keyboardHeight > 0 { isKeyboardOnScreen = true }
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
                place.keyboardHeight = 0
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidChangeFrameNotification)) { _ in
                isKeyboardOnScreen = place.keyboardHeight > 0
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidHideNotification)) { _ in
                isKeyboardOnScreen = false
            }
            .onDisappear { place = PadSheetOnMap() }
    }

    private var short: PresentationDetent { .height(shortHeight) }

    private var heights: Set<PresentationDetent> {
        if isBesideMap { [.large] } else if isKeyboardOnScreen { [short] } else { [short, .large] }
    }

    private var height: Binding<PresentationDetent> {
        Binding {
            isBesideMap || (isTall && !isKeyboardOnScreen) ? .large : short
        } set: { height in
            if !isBesideMap { isTall = height == .large }
        }
    }

    /// How much of the screen the keyboard takes from the bottom, zero for one that floats or goes away.
    private static func keyboardHeight(after change: Notification) -> CGFloat {
        guard let screen = (change.object as? UIScreen)?.bounds,
              let frame = change.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect,
              frame.maxY >= screen.maxY else { return 0 }
        let height = screen.maxY - frame.minY
        return height > lowestKeyboard ? height : 0
    }
}

/// As wide as a page above the map, and beside it as wide as a phone.
@available(iOS 18.0, *)
private struct PadMapSheetSizing: PresentationSizing {
    let isBesideMap: Bool

    private static let widthBesideMap: CGFloat = 400

    func proposedSize(for root: PresentationSizingRoot, context: PresentationSizingContext) -> ProposedViewSize {
        let page = PagePresentationSizing.page.proposedSize(for: root, context: context)
        return isBesideMap ? ProposedViewSize(width: Self.widthBesideMap, height: page.height) : page
    }
}

private extension View {
    @ViewBuilder
    func padSheetSide(isBesideMap: Bool) -> some View {
        if #available(iOS 27.0, *) {
            presentationSizing(PadMapSheetSizing(isBesideMap: isBesideMap))
                .presentationPlacement(isBesideMap ? .leading : .automatic)
        } else if #available(iOS 18.0, *) {
            presentationSizing(.page)
        } else {
            self
        }
    }
}
