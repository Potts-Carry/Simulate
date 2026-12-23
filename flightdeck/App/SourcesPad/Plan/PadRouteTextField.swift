import FlightDeckKit
import UIKit

/// Text field that reports Backspace on an empty field, hardware arrow, tab and escape keys, and
/// keeps anything but route characters out.
final class PadAsciiBackspaceTextField: UITextField {
    var onDeleteWhenEmpty: (() -> Void)?
    var onRejectNonAscii: (() -> Void)?
    var onTextEdited: ((String) -> Void)?
    var onMoveArrowLeft: (() -> Bool)?
    var onMoveArrowRight: (() -> Bool)?
    var onMoveArrowUp: (() -> Bool)?
    var onMoveArrowDown: (() -> Bool)?
    var onTabKey: (() -> Void)?
    var onEscapeKey: (() -> Void)?
    var onUndoRoute: (() -> Void)?
    var onRedoRoute: (() -> Void)?

    override var keyCommands: [UIKeyCommand]? {
        [
            (UIKeyCommand.inputLeftArrow, UIKeyModifierFlags(), #selector(handleLeftArrowKey)),
            (UIKeyCommand.inputRightArrow, UIKeyModifierFlags(), #selector(handleRightArrowKey)),
            (UIKeyCommand.inputUpArrow, UIKeyModifierFlags(), #selector(handleUpArrowKey)),
            (UIKeyCommand.inputDownArrow, UIKeyModifierFlags(), #selector(handleDownArrowKey)),
            ("\t", UIKeyModifierFlags(), #selector(handleTabKey)),
            (UIKeyCommand.inputEscape, UIKeyModifierFlags(), #selector(handleEscapeKey)),
            ("z", .control, #selector(handleUndoKey)),
            ("z", .command, #selector(handleUndoKey)),
            ("z", [.control, .shift], #selector(handleRedoKey)),
            ("z", [.command, .shift], #selector(handleRedoKey)),
            ("y", .control, #selector(handleRedoKey)),
        ].map { input, modifiers, action in
            let command = UIKeyCommand(input: input, modifierFlags: modifiers, action: action)
            command.wantsPriorityOverSystemBehavior = true
            return command
        }
    }

    @objc private func handleUndoKey() {
        if (text ?? "").isEmpty {
            onUndoRoute?()
        } else {
            undoManager?.undo()
        }
    }

    @objc private func handleRedoKey() {
        if (text ?? "").isEmpty {
            onRedoRoute?()
        } else {
            undoManager?.redo()
        }
    }

    @objc private func handleLeftArrowKey() {
        if !(onMoveArrowLeft?() ?? false) {
            moveCaret(by: -1)
        }
    }

    @objc private func handleRightArrowKey() {
        if !(onMoveArrowRight?() ?? false) {
            moveCaret(by: 1)
        }
    }

    @objc private func handleUpArrowKey() {
        if !(onMoveArrowUp?() ?? false) {
            let start = beginningOfDocument
            selectedTextRange = textRange(from: start, to: start)
        }
    }

    @objc private func handleDownArrowKey() {
        if !(onMoveArrowDown?() ?? false) {
            let end = endOfDocument
            selectedTextRange = textRange(from: end, to: end)
        }
    }

    @objc private func handleTabKey() {
        onTabKey?()
    }

    @objc private func handleEscapeKey() {
        onEscapeKey?()
    }

    private func moveCaret(by delta: Int) {
        guard let range = selectedTextRange else {
            let anchor = (delta < 0) ? beginningOfDocument : endOfDocument
            selectedTextRange = textRange(from: anchor, to: anchor)
            return
        }
        if !range.isEmpty {
            let collapsed = (delta < 0) ? range.start : range.end
            selectedTextRange = textRange(from: collapsed, to: collapsed)
            return
        }
        if let next = position(from: range.start, offset: delta) {
            selectedTextRange = textRange(from: next, to: next)
        } else if delta < 0 {
            let start = beginningOfDocument
            selectedTextRange = textRange(from: start, to: start)
        } else {
            let end = endOfDocument
            selectedTextRange = textRange(from: end, to: end)
        }
    }

    override func deleteBackward() {
        let wasEmpty = (text ?? "").isEmpty
        super.deleteBackward()
        if wasEmpty {
            onDeleteWhenEmpty?()
        } else {
            onTextEdited?(text ?? "")
        }
    }

    override func insertText(_ inserted: String) {
        if inserted == "\n" {
            _ = delegate?.textFieldShouldReturn?(self)
            return
        }
        if inserted == "\t" {
            onTabKey?()
            return
        }
        guard RouteAsciiInput.normalized(inserted) != nil else {
            onRejectNonAscii?()
            return
        }
        super.insertText(inserted)
    }
}
