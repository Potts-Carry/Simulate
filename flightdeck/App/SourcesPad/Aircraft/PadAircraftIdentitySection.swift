import FlightDeckKit
import SwiftUI

/// Tail number, type and the other names of the aircraft.
struct PadAircraftIdentitySection: View {
    let editor: PadAircraftEditor
    let state: VehicleEditorState
    @Binding var guide: PadIcaoReferenceSection?

    private var identity: VehicleIdentity { state.vehicle.identity }

    var body: some View {
        PadSection("Identity") {
            PadAircraftRow(editor: editor, field: .aircraftId) {
                PadTextRow(
                    label: "Tail number", detail: registry, prompt: "Required",
                    text: text(identity.registration) { .setRegistration($0) }
                )
                .padCodeKeyboard()
            }
            PadAircraftRegistryRows(editor: editor)
            PadDivider()
            PadAircraftRow(editor: editor, field: .aircraftType) {
                PadTextRow(
                    label: "Aircraft type", detail: "ICAO designator such as C172, or ZZZZ if it has none",
                    prompt: "Required",
                    text: text(identity.aircraftType.displayCode) {
                        .setAircraftType(
                            code: $0, typDescription: identity.aircraftType.typDescription, autoWake: true
                        )
                    }
                )
                .padCodeKeyboard()
            }
            if state.requiresTypDescription {
                PadDivider()
                PadAircraftRow(editor: editor, field: .field18Typ) {
                    PadTextRow(
                        label: "Type of aircraft in words", prompt: "Required",
                        text: text(identity.aircraftType.typDescription ?? "") {
                            .setAircraftType(code: "ZZZZ", typDescription: $0, autoWake: false)
                        }
                    )
                }
            }
            PadDivider()
            wake
            PadDivider()
            PadTextRow(
                label: "Callsign", detail: "If ATC knows the aircraft by another name than the tail number",
                text: text(identity.defaultCallsign ?? "") { .setDefaultCallsign($0) }
            )
            .padCodeKeyboard()
            PadDivider()
            address
            PadDivider()
            PadTextRow(label: "Name in this app", text: text(state.vehicle.displayName) { .setDisplayName($0) })
        } accessory: {
            PadAircraftGuideButton(section: .general, guide: $guide)
        }
    }

    /// The registry that the tail number belongs to.
    private var registry: String? {
        guard let known = editor.classification else { return nil }
        return [known.authorityLabel, known.classHint ?? ""].filter { !$0.isEmpty }.joined(separator: ". ")
    }

    private var wake: some View {
        PadAircraftRow(
            editor: editor, field: .wakeTurbulence,
            advice: state.wakeTurbulenceHint.map { PadProblem(status: .caution, text: $0) }
        ) {
            PadMenuRow(
                label: "Wake category", detail: editor.catalog.wakeDoc(for: identity.wakeTurbulence)?.detail,
                selection: Binding { identity.wakeTurbulence } set: { editor.send(.setWakeTurbulence($0)) }
            ) {
                ForEach(WakeTurbulenceCategory.allCases, id: \.self) { Text($0.words).tag($0) }
            }
        }
    }

    @ViewBuilder
    private var address: some View {
        PadAircraftRow(editor: editor, field: .field18Code) {
            PadTextRow(
                label: "Transponder address", detail: "Six digits 0 to 9 and A to F",
                text: text(identity.icao24Hex ?? "") { .setIcao24Hex($0) }
            )
            .padCodeKeyboard()
        }
        if let computed = editor.computedAddress {
            PadDivider()
            PadActionRow(title: "Use \(computed)", detail: "Computed from the tail number") {
                editor.send(.setIcao24Hex(computed))
            }
        }
    }

    private func text(_ value: String, _ action: @escaping (String) -> VehicleEditorAction) -> Binding<String> {
        Binding { value } set: { editor.send(action($0)) }
    }
}
