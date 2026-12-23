import SwiftUI

/// Row that opens another page or sheet.
struct PadLinkRow: View {
    let label: String
    var detail: String?
    var status: PadStatus?
    let action: () -> Void

    var body: some View {
        Button(action: action) { PadLinkLabel(label: label, detail: detail, status: status) }
            .buttonStyle(.plain)
    }
}

/// Look of a row that opens something, for navigation links.
struct PadLinkLabel: View {
    let label: String
    var detail: String?
    var status: PadStatus?

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            PadRowLabel(text: label, detail: detail, status: status)
            Spacer(minLength: PadStyle.Space.medium)
            PadDisclosure()
        }
        .padRow()
    }
}
