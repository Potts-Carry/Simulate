import FlightDeckKit
import SwiftUI

/// Whom Flight Service calls when the aircraft does not arrive.
struct PadFilingPilotSection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    private static let fields: [PadFilingField] = [.pilotName, .pilotPhone, .pilotHomeBase, .pilotHomeBasePhone]

    var body: some View {
        PadFilingClosableSection(model: model, group: .pilot, title: "Pilot", summary: summary) {
            PadFilingGroupProblems(model: model, group: .pilot)
            ForEach(Self.fields, id: \.self) { field in
                PadFilingTextRow(model: model, field: field, focus: focus)
                PadDivider()
            }
            PadActionRow(
                title: "Edit your pilot profile", detail: "Fills in every new plan. Changes above are for this flight only."
            ) { model.presented = .pilot }
        }
    }

    private var summary: String {
        let pilot = state.record.plan.pilotData
        let missing = [(pilot.fullName, "name"), (pilot.phone, "phone"), (pilot.homeBase, "home base")]
            .filter(\.0.isEmpty).map(\.1)
        return missing.isEmpty ? "\(pilot.fullName), \(pilot.phone)" : "Missing: \(missing.joined(separator: ", "))"
    }
}
