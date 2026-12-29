import FlightDeckKit
import SwiftUI

/// A typed field with its label, its unit and its problems.
struct PadFilingTextRow: View {
    let model: PadFilingModel
    let field: PadFilingField
    let focus: FocusState<PadFilingField?>.Binding
    /// Replaces the usual name where the same field means something more specific.
    var label: String?
    var detail: String?

    private var name: String { label ?? field.label }

    var body: some View {
        PadFilingRow(model: model, place: .field(field)) {
            PadInputRow(label: name, detail: detail, isLong: field.isLong) {
                focus.wrappedValue = field
            } input: {
                input
            }
        }
    }

    private var input: some View {
        HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.tight) {
            PadCorrectedTextField(name, text: text, prompt: prompt, axis: field.isLong ? .vertical : .horizontal)
                .font(.padValue)
                // Brighter than the prompt, so that an empty field does not look filled in.
                .foregroundStyle(.primary)
                .lineLimit(field.isLong ? 1...8 : 1...1)
                .focused(focus, equals: field)
                .submitLabel(.done)
                .onSubmit { focus.wrappedValue = nil }
                .textInputAutocapitalization(capitalization)
                .keyboardType(keyboard)
                .autocorrectionDisabled()
                .accessibilityLabel(name)
                .accessibilityHint(model.problems[.field(field)]?.map(\.text).joined(separator: " ") ?? "")
            if let unit = model.unit(of: field) {
                Text(unit).font(.padValue).foregroundStyle(.secondary)
            }
        }
    }

    private var prompt: Text {
        Text(field.prompt).foregroundStyle(.secondary)
    }

    private var text: Binding<String> {
        Binding {
            model.text(of: field)
        } set: { text in
            // A field that grows with its text takes Return as a line break. None of these texts
            // can contain one.
            guard text.contains(where: \.isNewline) else { return model.write(text, in: field) }
            model.write(text.split(whereSeparator: \.isNewline).joined(separator: " "), in: field)
            focus.wrappedValue = nil
        }
    }

    private var capitalization: TextInputAutocapitalization {
        if field.isPhone { return .never }
        if field == .aircraftColor { return .characters }
        return switch field.kind {
        case .words: field == .pilotName ? .words : .sentences
        case .duration: .never
        case .departure, .aerodrome, .speed, .level, .levelOrVfrAltitude, .people, .code: .characters
        }
    }

    private var keyboard: UIKeyboardType {
        if field.isPhone { return .phonePad }
        return switch field.kind {
        case .duration, .speed, .level, .levelOrVfrAltitude, .people: .numbersAndPunctuation
        case .departure, .aerodrome, .code, .words: .asciiCapable
        }
    }
}
