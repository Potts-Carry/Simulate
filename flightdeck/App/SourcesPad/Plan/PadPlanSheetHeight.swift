import SwiftUI

/// Keeps the map in sight above the plan while a keyboard is on the screen. A sheet that may be full height
/// is made so by iPadOS as soon as a keyboard comes up, and one that may not stands on the keyboard. iPadOS
/// dims the map meanwhile, and the first tap on it puts the keyboard away.
struct PadPlanSheetHeight: ViewModifier {
    @Binding var height: PresentationDetent
    /// Height of the keyboard that the sheet stands on, or zero.
    @Binding var keyboardHeight: CGFloat
    /// The full height comes back only once the keyboard has gone. Offered while the keyboard is still on its
    /// way out, iPadOS takes it at once.
    @State private var isKeyboardOnScreen = false

    /// The bar that a connected keyboard leaves on the screen is lower than this.
    private static let lowestKeyboard: CGFloat = 150

    func body(content: Content) -> some View {
        content
            .presentationDetents(isKeyboardOnScreen ? [.padPlanShort] : [.padPlanShort, .large], selection: $height)
            .padMapSheetChrome()
            .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillChangeFrameNotification)) { note in
                keyboardHeight = height == .padPlanShort ? Self.keyboardHeight(after: note) : 0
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
            .onDisappear { keyboardHeight = 0 }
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
