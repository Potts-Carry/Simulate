import SwiftUI

/// Problems in words, with the symbol of how serious they are.
struct PadProblemList: View {
    let problems: [PadProblem]

    var body: some View {
        if !problems.isEmpty {
            VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                ForEach(Array(problems.enumerated()), id: \.offset) { _, problem in
                    PadStatusLabel(status: problem.status, text: problem.text)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("\(problem.status.spoken): \(problem.text)")
                }
            }
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.bottom, PadStyle.Space.medium)
        }
    }
}
