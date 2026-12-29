import FlightDeckKit
import Foundation

extension PadFilingModel {
    /// Text to show in `field`.
    func text(of field: PadFilingField) -> String {
        if let draft = drafts[field] { return draft }
        guard let record else { return "" }
        let shown = FilingFormText.show(field.stored(in: record), as: field.kind)
        return focused == field ? shown.editable : shown.text
    }

    func unit(of field: PadFilingField) -> String? {
        FilingFormText.unit(of: text(of: field), as: field.kind)
    }

    func write(_ text: String, in field: PadFilingField) {
        guard text != self.text(of: field) else { return }
        drafts[field] = switch field {
        case .aircraftColor: AircraftColors(typed: text).text
        default: field.kind == .code ? text.uppercased() : text
        }
        touched.insert(.field(field))
        saveTask?.cancel()
        guard field.savesWhileTyping else { return }
        saveTask = Task { [weak self] in
            // Cancelled by the next keystroke.
            guard (try? await Task.sleep(for: .milliseconds(550))) != nil else { return }
            self?.save(field)
        }
    }

    func moveFocus(from old: PadFilingField?, to new: PadFilingField?) {
        focused = new
        if let old { finish(old) }
    }

    /// Stores what was written and shows the plan's value again, unless the text cannot be used:
    /// then it stays, with the reason under it.
    private func finish(_ field: PadFilingField) {
        saveTask?.cancel()
        let wasWritten = drafts[field] != nil
        save(field)
        if field == .aircraftColor, wasWritten { saveColorsWithAircraft() }
        if let draft = drafts[field], problem(in: draft, for: field) == nil, !isKeptAsDraft(field) {
            drafts[field] = nil
        }
        refreshProblems()
    }

    private func saveColorsWithAircraft() {
        guard let record else { return }
        do {
            try controller.saveAircraftColors(of: record)
        } catch {
            failure = "The colors were not saved with the aircraft: \(error.localizedDescription)"
        }
    }

    /// Stores every text that can be used.
    func finishAll() {
        for field in Array(drafts.keys) { finish(field) }
    }

    private func save(_ field: PadFilingField) {
        guard let record, let draft = drafts[field],
              case let .value(value) = read(draft, for: field),
              value != field.stored(in: record),
              let action = field.change(to: value, in: record) else { return }
        send(action, touching: .field(field))
    }

    /// Fields outside the plan have nowhere else to keep their text.
    private func isKeptAsDraft(_ field: PadFilingField) -> Bool { field == .landingPlace }

    private func read(_ draft: String, for field: PadFilingField) -> FilingTextReading {
        let takesVfrAltitude = field.kind == .level && state?.allowVfrNnnLevel == true
        return FilingFormText.read(draft, as: takesVfrAltitude ? .levelOrVfrAltitude : field.kind)
    }

    /// Why `draft` cannot be used, or nil when the plan has it.
    func problem(in draft: String, for field: PadFilingField) -> String? {
        switch read(draft, for: field) {
        case let .problem(text): text
        case let .value(value):
            if field.isReadBack, let record, field.stored(in: record) != value {
                "Flight Service has no way to write this. Check it."
            } else {
                nil
            }
        }
    }

    var hasUnusableDraft: Bool {
        drafts.contains { problem(in: $1, for: $0) != nil }
    }

    /// Puts a stored value in place of whatever is written in `field`.
    func replace(_ field: PadFilingField, with stored: String) {
        saveTask?.cancel()
        drafts[field] = nil
        guard let record, let action = field.change(to: stored, in: record) else { return }
        send(action, touching: .field(field))
    }
}
