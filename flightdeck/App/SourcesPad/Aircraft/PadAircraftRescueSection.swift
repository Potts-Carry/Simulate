import FlightDeckKit
import SwiftUI

/// What searchers would look for.
struct PadAircraftRescueSection: View {
    @Bindable var editor: PadAircraftEditor
    let vehicle: UserVehicle

    var body: some View {
        PadSection(
            "Search and rescue",
            note: "Goes into every new flight plan, where it can still be changed. Colors changed there change here, too."
        ) {
            PadAircraftRow(editor: editor, field: .aircraftColor) {
                PadTextRow(
                    label: "Aircraft colors", detail: AircraftColors(typed: editor.colors).note, prompt: "Required",
                    isLong: true, isCorrectedWhileTyping: true, text: $editor.colors
                )
                .padCodeKeyboard()
            }
            PadDivider()
            PadAircraftRow(editor: editor, field: .survivalEquipment) {
                PadSurvivalEquipmentFields(
                    sar: vehicle.sar,
                    onEmergencyRadios: { vhf, uhf, elba in
                        editor.send(.setEmergencyRadios(vhf: vhf, uhf: uhf, elba: elba))
                    },
                    onSurvivalEquipment: { polar, desert, maritime, jungle in
                        editor.send(
                            .setSurvivalEquipment(polar: polar, desert: desert, maritime: maritime, jungle: jungle)
                        )
                    },
                    onLifeJackets: { light, fluorescent, uhf, vhf in
                        editor.send(.setJackets(light: light, fluorescent: fluorescent, uhf: uhf, vhf: vhf))
                    },
                    onDinghies: { editor.send(.setDinghies($0)) }
                )
            }
        }
    }
}
