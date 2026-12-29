import FlightDeckKit
import SwiftUI

/// The pilot that Flight Service can call. Values and problems come from Rust.
struct PadPilotProfileSheet: View {
    let controller: FlightDeckController

    @Environment(\.dismiss) private var dismiss
    @State private var state: PilotProfileEditorState?
    @State private var failure: String?
    @State private var hasTriedToSave = false

    var body: some View {
        NavigationStack {
            PadPage {
                if let failure {
                    PadSection { PadStatusLabel(status: .stop, text: failure).padRow() }
                }
                if let state {
                    contact(state)
                    zone(state.profile)
                    PadSection("In the flight plan") {
                        PadCodeRow(label: "Contact for Flight Service", code: shown(state.pilotDataPreview))
                        PadDivider()
                        PadCodeRow(label: "Pilot in command", code: shown(state.picPreview ?? ""))
                    }
                }
            }
            .navigationTitle("Pilot")
            .navigationBarTitleDisplayMode(.inline)
            .padFormBar()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save", action: save).disabled(state == nil)
                }
            }
        }
        .padSheet()
        .onAppear(perform: load)
    }

    private func contact(_ state: PilotProfileEditorState) -> some View {
        let contact = state.profile.contact
        return PadSection("Pilot in command", note: "Flight Service calls these numbers when a flight is overdue.") {
            row(state, .pilotName) {
                PadTextRow(label: "Name", prompt: "Required", text: text(contact.fullName) { .setFullName($0) })
                    .textInputAutocapitalization(.words)
                    .textContentType(.name)
            }
            PadDivider()
            row(state, .pilotPhone) {
                PadTextRow(label: "Phone", prompt: "Required", text: text(contact.phone) { .setPhone($0) })
                    .keyboardType(.numbersAndPunctuation)
                    .textContentType(.telephoneNumber)
            }
            PadDivider()
            row(state, .pilotHomeBase) {
                PadTextRow(
                    label: "Home base", detail: "Airport of the aircraft, such as N51", prompt: "Required", text: text(contact.homeBase) { .setHomeBase($0) }
                )
                .padCodeKeyboard()
            }
            PadDivider()
            PadTextRow(label: "Home base phone", text: text(contact.homeBasePhone ?? "") { .setHomeBasePhone($0) })
                .keyboardType(.numbersAndPunctuation)
            PadProblemList(problems: problems(of: state, at: .pilotData))
        }
    }

    /// New flight plans start with this zone. The filing form can change it for one flight.
    private func zone(_ profile: PilotProfile) -> some View {
        let now = Date()
        let chosen = PadFilingZone(
            label: profile.preferredTzLabel, offsetMinutes: Int(profile.preferredTzOffsetMinutes), at: now
        )
        return PadSection("Departure times") {
            PadMenuRow(
                label: "Time zone", detail: chosen.isUtc ? nil : chosen.offset(at: now),
                selection: Binding { chosen } set: { zone in
                    send(.setTimezone(
                        offsetMinutes: Int32(zone.timeZone.secondsFromGMT(for: now) / 60), label: zone.identifier
                    ))
                }
            ) {
                ForEach(PadFilingZone.choices(including: chosen)) { Text($0.name).tag($0) }
            }
        }
    }

    private func row(
        _ state: PilotProfileEditorState, _ field: ValidationField, @ViewBuilder content: () -> some View
    ) -> some View {
        PadProblemRow(problems: problems(of: state, at: field), content: content)
    }

    private static let emptyRows: Set<String> = ["missing_pilot_name", "missing_pilot_phone", "missing_home_base"]

    /// Empty rows are a mistake only once the pilot wants to save them.
    private func problems(of state: PilotProfileEditorState, at field: ValidationField) -> [PadProblem] {
        state.issues.filter { $0.field == field && (hasTriedToSave || !Self.emptyRows.contains($0.code)) }
            .map { PadProblem($0) }
    }

    private func shown(_ text: String) -> String { text.isEmpty ? "Not complete" : text }

    private func text(_ value: String, _ action: @escaping (String) -> PilotProfileEditorAction) -> Binding<String> {
        Binding { value } set: { send(action($0)) }
    }

    private func load() {
        guard state == nil else { return }
        do {
            state = try FplBridge.pilotEditorInit(controller.pilotProfile)
        } catch {
            failure = "The pilot could not be loaded: \(error.localizedDescription)"
        }
    }

    private func send(_ action: PilotProfileEditorAction) {
        guard let state else { return }
        do {
            self.state = try FplBridge.pilotEditorReduce(state, action: action)
            failure = nil
        } catch {
            failure = "The change was not accepted: \(error.localizedDescription)"
        }
    }

    private func save() {
        guard let state else { return }
        guard state.canSave else {
            withAnimation { hasTriedToSave = true }
            return
        }
        do {
            try controller.savePilotProfile(state.profile)
            dismiss()
        } catch {
            failure = "The pilot was not saved: \(error.localizedDescription)"
        }
    }
}
