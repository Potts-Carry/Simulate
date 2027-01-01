import SwiftUI
import UIKit

extension View {
    /// Keeps the app dark, also at night in a device that is set to light: pages, the keyboard, alerts and menus.
    ///
    /// `preferredColorScheme` would fix the colour of the clock and the signal as well. Left alone, iPadOS makes
    /// them black over a bright map and white over a dark one.
    func padDarkWindow() -> some View {
        environment(\.colorScheme, .dark).background(PadDarkWindow().allowsHitTesting(false).accessibilityHidden(true))
    }
}

/// Finds the window it is in, whichever scene that belongs to.
private struct PadDarkWindow: UIViewRepresentable {
    func makeUIView(context: Context) -> WindowFinder { WindowFinder() }

    func updateUIView(_ view: WindowFinder, context: Context) {}

    final class WindowFinder: UIView {
        override func didMoveToWindow() {
            super.didMoveToWindow()
            window?.overrideUserInterfaceStyle = .dark
        }
    }
}
