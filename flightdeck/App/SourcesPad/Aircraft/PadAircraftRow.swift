import FlightDeckKit
import SwiftUI

/// A row of the aircraft editor with its problems. It is also the place a problem count leads to.
struct PadAircraftRow<Content: View>: View {
    let editor: PadAircraftEditor
    let field: ValidationField
    /// Something to check that does not keep the aircraft from being saved.
    var advice: PadProblem?
    @ViewBuilder let content: Content

    var body: some View {
        PadProblemRow(problems: editor.problems(at: field) + [advice].compactMap { $0 }) { content }
            .id(field)
            .onChange(of: editor.jump, initial: true) { editor.arrive(at: field) }
    }
}
