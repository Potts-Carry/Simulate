import FlightDeckKit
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
    ///   - coveredTop: What the controls at the top of the map cover.
    func padMapSheetPlace(
        isBesideMap: Bool, shortHeight: CGFloat, coveredTop: CGFloat, isTall: Binding<Bool>,
        place: Binding<PadSheetOnMap>
    ) -> some View {
        modifier(PadMapSheetPlace(
            isBesideMap: isBesideMap, shortHeight: shortHeight, coveredTop: coveredTop, isTall: isTall, place: place
        ))
    }
}

/// Keeps the map in sight while the sheet is open and a keyboard is on the screen.
///
/// Above the sheet: one that may be full height is made so by iPadOS as soon as a keyboard comes up, and one
/// that may not stands on the keyboard. iPadOS dims the map meanwhile, and the first tap on it puts the keyboard
/// away. In a low window the sheet and the keyboard leave nothing of the map that is worth seeing, so there the
/// sheet gets the full height. Beside the sheet: it is as high as the window.
private struct PadMapSheetPlace: ViewModifier {
    let isBesideMap: Bool
    let shortHeight: CGFloat
    let coveredTop: CGFloat
    @Binding var isTall: Bool
    @Binding var place: PadSheetOnMap
    /// The full height comes back only once the keyboard has gone. Offered while the keyboard is still on its
    /// way out, iPadOS takes it at once.
    @State private var isKeyboardOnScreen = false

    /// The bar that a connected keyboard leaves on the screen is lower than this.
    private static let lowestKeyboard: CGFloat = 150

    func body(content: Content) -> some View {
        content
            .padSheetHeights(heights, selection: height)
            // The map is neither dimmed nor out of reach.
            .presentationBackgroundInteraction(.enabled(upThrough: isBesideMap ? .large : short))
            .presentationBackground(PadTheme.background.opacity(0.95))
            .presentationDragIndicator(isBesideMap ? .hidden : .visible)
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
                let keyboard = Self.keyboardHeight(after: note)
                place.keyboardHeight = isBesideMap || (!isTall && leavesMap(above: keyboard)) ? keyboard : 0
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

    private func leavesMap(above keyboard: CGFloat) -> Bool {
        guard let window = place.window else { return true }
        return MapCardHeight.leavesMap(
            inWindowOf: window.height, short: shortHeight, keyboard: keyboard, top: coveredTop
        )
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
