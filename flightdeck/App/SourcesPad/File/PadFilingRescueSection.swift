import FlightDeckKit
import SwiftUI

/// What searchers would look for: colors, radios and survival equipment of Item 19.
struct PadFilingRescueSection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    private var rescue: SurvivalAndAppearance { state.record.plan.supplementary.sar }
    private var colors: AircraftColors { AircraftColors(typed: model.text(of: .aircraftColor)) }

    var body: some View {
        PadFilingClosableSection(model: model, group: .rescue, title: "Search and rescue", summary: summary) {
            PadFilingGroupProblems(model: model, group: .rescue)
            PadFilingTextRow(model: model, field: .aircraftColor, focus: focus, detail: colors.note)
            PadDivider()
            PadFilingRow(model: model, place: .survival) { equipment }
            PadDivider()
            PadFilingTextRow(
                model: model, field: .supplementalRemarks, focus: focus, detail: state.supplementalRmkHint
            )
        }
    }

    private var equipment: PadSurvivalEquipmentFields {
        PadSurvivalEquipmentFields(
            sar: rescue,
            onEmergencyRadios: { vhf, uhf, elba in
                model.send(.setEmergencyRadios(vhf: vhf, uhf: uhf, elba: elba), touching: .survival)
            },
            onSurvivalEquipment: { polar, desert, maritime, jungle in
                model.send(
                    .setSurvivalEquipment(polar: polar, desert: desert, maritime: maritime, jungle: jungle),
                    touching: .survival
                )
            },
            onLifeJackets: { light, fluorescent, uhf, vhf in
                model.send(
                    .setLifeJackets(light: light, fluorescent: fluorescent, uhf: uhf, vhf: vhf), touching: .survival
                )
            },
            onDinghies: { model.send(.setDinghies($0), touching: .survival) }
        )
    }

    private var summary: String {
        let carried = equipment.carried
        let equipment = carried.isEmpty ? "no survival equipment" : carried.joined(separator: ", ")
        return colors.meaning.map { "\($0); \(equipment)" } ?? "Aircraft colors missing"
    }
}
