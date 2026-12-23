import FlightDeckKit
import SwiftUI

/// Fuel and people, which decide how long and for whom a search would go on: Item 19.
struct PadFilingFuelSection: View {
    let model: PadFilingModel
    let focus: FocusState<PadFilingField?>.Binding

    var body: some View {
        PadSection("Fuel and people") {
            PadFilingGroupProblems(model: model, group: .fuel)
            PadFilingTextRow(
                model: model, field: .fuelEndurance, focus: focus, detail: model.reserveSummary ?? "As flying time"
            )
            PadDivider()
            PadFilingTextRow(model: model, field: .personsOnBoard, focus: focus)
        }
    }
}
