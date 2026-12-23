import SwiftUI

/// Part of a message exactly as it is sent.
struct PadCodeRow: View {
    var label = "Sent as"
    let code: String

    var body: some View {
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            Text(label).font(.padNote).foregroundStyle(.secondary)
            Text(code).font(.padCode).textSelection(.enabled)
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }
}
