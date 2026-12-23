import SwiftUI

/// Name of a row with a quieter line below it: what it is based on, or, with a status, what is
/// wrong with it.
struct PadRowLabel: View {
    let text: String
    var detail: String?
    var status: PadStatus?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(text).font(.padBody)
            if let detail {
                if let status {
                    PadStatusLabel(status: status, text: detail)
                } else {
                    Text(detail).font(.padNote).foregroundStyle(.secondary)
                }
            }
        }
        .multilineTextAlignment(.leading)
    }
}
