import FlightDeckKit
import SwiftUI

/// Route, speed and altitude: Item 15.
struct PadFilingRouteSection: View {
    let model: PadFilingModel
    let focus: FocusState<PadFilingField?>.Binding

    var body: some View {
        PadSection("Route") {
            PadFilingGroupProblems(model: model, group: .route)
            PadFilingTextRow(model: model, field: .route, focus: focus)
            PadFilingUnknownPoints(model: model, slot: .active)
            PadDivider()
            PadFilingTextRow(model: model, field: .speed, focus: focus)
            PadDivider()
            PadFilingTextRow(model: model, field: .level, focus: focus)
        }
    }
}
