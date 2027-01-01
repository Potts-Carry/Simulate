import SwiftUI

/// A text field for a text that is corrected while it is typed, such as codes in capitals.
///
/// A `TextField` goes on showing what was typed even when its binding answers with another text, so
/// the text is held here and replaced by the answer. That has to be a change to the field: the
/// answer comes after the typed text was drawn, and to a newer text there is a newer answer.
struct PadCorrectedTextField: View {
    let label: String
    let prompt: Text
    let axis: Axis
    @Binding var text: String

    @State private var typed: String
    /// What `text` made of the last typing.
    @State private var answer: String

    init(_ label: String, text: Binding<String>, prompt: Text, axis: Axis) {
        self.label = label
        self.prompt = prompt
        self.axis = axis
        _text = text
        _typed = State(initialValue: text.wrappedValue)
        _answer = State(initialValue: text.wrappedValue)
    }

    var body: some View {
        TextField(label, text: Binding { typed } set: { take($0) }, prompt: prompt, axis: axis)
            .onChange(of: typed) { _, drawn in
                guard drawn != answer else { return }
                Task {
                    if typed == drawn { typed = answer }
                }
            }
            .onChange(of: text) { _, new in
                guard new != answer else { return }
                answer = new
                typed = new
            }
    }

    private func take(_ new: String) {
        guard new != typed else { return }
        text = new
        answer = text
        typed = new
    }
}
