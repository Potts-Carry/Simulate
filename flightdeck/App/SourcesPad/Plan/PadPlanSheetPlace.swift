import SwiftUI

extension View {
    /// Leaves a part of the map usable beside or above the plan sheet.
    func padPlanSheetPlace(
        isBesideMap: Bool, height: Binding<PresentationDetent>, keyboardHeight: Binding<CGFloat>,
        coveredLeft: Binding<CGFloat>, window: Binding<CGSize?>
    ) -> some View {
        modifier(PadPlanSheetPlace(
            isBesideMap: isBesideMap, height: height, keyboardHeight: keyboardHeight, coveredLeft: coveredLeft,
            window: window
        ))
    }
}

/// Keeps the map in sight while the plan is open and a keyboard is on the screen.
///
/// Above the plan: a sheet that may be full height is made so by iPadOS as soon as a keyboard comes up, and one
/// that may not stands on the keyboard. iPadOS dims the map meanwhile, and the first tap on it puts the keyboard
/// away. Beside the plan: the sheet is as high as the window.
private struct PadPlanSheetPlace: ViewModifier {
    let isBesideMap: Bool
    /// The height above which the map is seen.
    @Binding var height: PresentationDetent
    /// Height of the keyboard that the sheet stands on, or zero.
    @Binding var keyboardHeight: CGFloat
    /// How much of the window the sheet beside the map takes from its left edge, or zero.
    @Binding var coveredLeft: CGFloat
    /// The size of the window around the sheet.
    @Binding var window: CGSize?
    /// The full height comes back only once the keyboard has gone. Offered while the keyboard is still on its
    /// way out, iPadOS takes it at once.
    @State private var isKeyboardOnScreen = false

    /// The bar that a connected keyboard leaves on the screen is lower than this.
    private static let lowestKeyboard: CGFloat = 150

    func body(content: Content) -> some View {
        content
            .presentationDetents(detents, selection: isBesideMap ? .constant(.large) : $height)
            .padMapSheetChrome(isBesideMap: isBesideMap)
            .padSheetSide(isBesideMap: isBesideMap)
            .onGeometryChange(for: CGFloat.self) { [isBesideMap] sheet in
                isBesideMap ? sheet.frame(in: .global).maxX : 0
            } action: { coveredLeft = $0 }
            .onWindowSizeChange { window = $0 }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
                keyboardHeight = isBesideMap || height == .padPlanShort ? Self.keyboardHeight(after: note) : 0
                if keyboardHeight > 0 { isKeyboardOnScreen = true }
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
                keyboardHeight = 0
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidChangeFrameNotification)) { _ in
                isKeyboardOnScreen = keyboardHeight > 0
            }
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardDidHideNotification)) { _ in
                isKeyboardOnScreen = false
            }
            .onDisappear {
                keyboardHeight = 0
                coveredLeft = 0
                window = nil
            }
    }

    private var detents: Set<PresentationDetent> {
        if isBesideMap { [.large] } else if isKeyboardOnScreen { [.padPlanShort] } else { [.padPlanShort, .large] }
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
private struct PadPlanSheetSizing: PresentationSizing {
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
            presentationSizing(PadPlanSheetSizing(isBesideMap: isBesideMap))
                .presentationPlacement(isBesideMap ? .leading : .automatic)
        } else if #available(iOS 18.0, *) {
            presentationSizing(.page)
        } else {
            self
        }
    }
}
