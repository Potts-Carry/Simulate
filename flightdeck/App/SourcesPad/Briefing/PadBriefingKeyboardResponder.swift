import SwiftUI
import UIKit

/// Lets the arrow keys and Return of a hardware keyboard step through the briefing items.
///
/// SwiftUI offers keys only to a focused view, and nothing on the map takes focus.
struct PadBriefingKeyboardResponderView: UIViewRepresentable {
    let isActive: Bool
    let onLeft: () -> Void
    let onRight: () -> Void
    let onUp: () -> Void
    let onDown: () -> Void
    let onReturn: () -> Void

    func makeUIView(context: Context) -> BriefingTourKeyResponderView {
        let view = BriefingTourKeyResponderView(frame: .zero)
        view.backgroundColor = .clear
        view.isUserInteractionEnabled = false
        sync(view)
        return view
    }

    func updateUIView(_ uiView: BriefingTourKeyResponderView, context: Context) {
        sync(uiView)
    }

    private func sync(_ view: BriefingTourKeyResponderView) {
        view.isActive = isActive
        view.onLeft = onLeft
        view.onRight = onRight
        view.onUp = onUp
        view.onDown = onDown
        view.onReturn = onReturn
        view.syncFirstResponder()
    }
}

@MainActor
final class BriefingTourKeyResponderView: UIView {
    var isActive: Bool = false
    var onLeft: (() -> Void)?
    var onRight: (() -> Void)?
    var onUp: (() -> Void)?
    var onDown: (() -> Void)?
    var onReturn: (() -> Void)?

    override var canBecomeFirstResponder: Bool {
        isActive
    }

    override var keyCommands: [UIKeyCommand]? {
        guard isActive else { return nil }
        return [
            (UIKeyCommand.inputLeftArrow, #selector(handleLeft)),
            (UIKeyCommand.inputRightArrow, #selector(handleRight)),
            (UIKeyCommand.inputUpArrow, #selector(handleUp)),
            (UIKeyCommand.inputDownArrow, #selector(handleDown)),
            ("\r", #selector(handleReturn)),
        ].map { input, action in
            let cmd = UIKeyCommand(input: input, modifierFlags: [], action: action)
            cmd.wantsPriorityOverSystemBehavior = true
            return cmd
        }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        syncFirstResponder()
    }

    func syncFirstResponder() {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            if self.isActive {
                guard let win = self.window, !Self.hasActiveTextInput(in: win) else { return }
                if !self.isFirstResponder {
                    _ = self.becomeFirstResponder()
                }
            } else if self.isFirstResponder {
                self.resignFirstResponder()
            }
        }
    }

    private static func hasActiveTextInput(in view: UIView) -> Bool {
        if view.isFirstResponder && (view is UITextField || view is UITextView) {
            return true
        }
        return view.subviews.contains { hasActiveTextInput(in: $0) }
    }

    @objc private func handleLeft() { onLeft?() }
    @objc private func handleRight() { onRight?() }
    @objc private func handleUp() { onUp?() }
    @objc private func handleDown() { onDown?() }
    @objc private func handleReturn() { onReturn?() }
}
