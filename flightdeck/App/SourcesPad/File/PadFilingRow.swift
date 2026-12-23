import SwiftUI

/// A row of the form with its problems. It is also the place a problem count leads to.
struct PadFilingRow<Content: View>: View {
    let model: PadFilingModel
    let place: PadFilingPlace
    @ViewBuilder let content: Content

    var body: some View {
        PadProblemRow(problems: model.problems[place] ?? []) { content }
            .id(place)
            // A row in a closed group does not exist until the group opens, so it reports itself.
            .onChange(of: model.jump, initial: true) { model.arrive(at: place) }
    }
}
