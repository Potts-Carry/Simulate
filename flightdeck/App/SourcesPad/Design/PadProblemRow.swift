import SwiftUI

/// A row with its problems directly under it.
struct PadProblemRow<Content: View>: View {
    let problems: [PadProblem]
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            content
            PadProblemList(problems: problems)
        }
        // A color given to `background` directly takes on the rounded shape of the card around it.
        .background { Rectangle().fill(tint) }
    }

    private var tint: Color {
        let worst = problems.contains { $0.status == .stop } ? PadStatus.stop : problems.first?.status
        guard let worst, worst != .note else { return .clear }
        return worst.tint.opacity(0.12)
    }
}
