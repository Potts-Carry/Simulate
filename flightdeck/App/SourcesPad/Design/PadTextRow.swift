import SwiftUI

/// A typed value with its label.
struct PadTextRow: View {
    let label: String
    var detail: String?
    var prompt = "Optional"
    var unit: String?
    var isLong = false
    /// Shows at once what `text` makes of the typed text. Not for a text that is trimmed when it is
    /// stored: a space at its end could never be typed.
    var isCorrectedWhileTyping = false
    @Binding var text: String

    @FocusState private var isFocused: Bool

    var body: some View {
        PadInputRow(label: label, detail: detail, isLong: isLong) {
            isFocused = true
        } input: {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.tight) {
                field
                .font(.padValue)
                // Brighter than the prompt, so that an empty field does not look filled in.
                .foregroundStyle(.primary)
                .lineLimit(isLong ? 1...8 : 1...1)
                .focused($isFocused)
                .submitLabel(.done)
                .autocorrectionDisabled()
                .accessibilityLabel(label)
                if let unit {
                    Text(unit).font(.padValue).foregroundStyle(.secondary)
                }
            }
        }
    }

    @ViewBuilder
    private var field: some View {
        let prompt = Text(prompt).foregroundStyle(.secondary)
        let axis: Axis = isLong ? .vertical : .horizontal
        if isCorrectedWhileTyping {
            PadCorrectedTextField(label, text: singleLine, prompt: prompt, axis: axis)
        } else {
            TextField(label, text: singleLine, prompt: prompt, axis: axis)
        }
    }

    private var singleLine: Binding<String> {
        Binding { text } set: { written in
            // A field that grows with its text takes Return as a line break.
            guard written.contains(where: \.isNewline) else { return text = written }
            text = written.split(whereSeparator: \.isNewline).joined(separator: " ")
            isFocused = false
        }
    }
}

extension View {
    /// Keyboard for identifiers and codes, which are written in capitals without accents.
    func padCodeKeyboard() -> some View {
        textInputAutocapitalization(.characters).keyboardType(.asciiCapable)
    }
}
