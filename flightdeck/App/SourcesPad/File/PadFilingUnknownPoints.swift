import FlightDeckKit
import SwiftUI

/// Names in a route that the navigation database does not have, so they are not on the map.
struct PadFilingUnknownPoints: View {
    let model: PadFilingModel
    let slot: PlanSlotId

    var body: some View {
        if model.isAuthoritative, let unknown = model.controller.compiledRoute(for: slot)?.unresolvedTokens,
           !unknown.isEmpty {
            PadProblemList(problems: [
                PadProblem(
                    status: .caution,
                    text: "\(unknown.joined(separator: ", ")) \(unknown.count == 1 ? "is" : "are") not in the navigation database"
                ),
            ])
        }
    }
}
