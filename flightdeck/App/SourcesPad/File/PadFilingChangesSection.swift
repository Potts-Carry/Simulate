import FlightDeckKit
import SwiftUI

/// Edits that Flight Service does not have yet, with the button that sends them.
struct PadFilingChangesSection: View {
    let model: PadFilingModel
    let state: FlightPlanFormState

    var body: some View {
        PadSection("Not sent yet", note: "Flight Service still has the plan as it was filed.") {
            ForEach(Array(state.filedDiffSummary.enumerated()), id: \.offset) { _, line in
                Text(line).font(.padDetail).padRow()
                PadDivider()
            }
            if let blocker = model.blocker(of: .amend) {
                PadStatusLabel(status: .caution, text: "These changes cannot be sent: \(blocker)").padRow()
            } else {
                Button { model.perform(.amend) } label: {
                    Text("Send amendment").frame(maxWidth: .infinity)
                }
                .padButton(isFirst: state.authBlockedReason == nil)
                .controlSize(.large)
                .disabled(model.work != nil)
                .padRow()
            }
        }
    }
}
