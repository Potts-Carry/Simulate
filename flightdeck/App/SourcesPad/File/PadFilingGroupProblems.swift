import SwiftUI

/// Problems that concern a whole group, at its head.
struct PadFilingGroupProblems: View {
    let model: PadFilingModel
    let group: PadFilingGroup

    var body: some View {
        if model.problems[.head(group)] != nil {
            PadFilingRow(model: model, place: .head(group)) {
                Color.clear.frame(height: PadStyle.Space.medium)
            }
            PadDivider()
        }
    }
}
