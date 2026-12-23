import SwiftUI

/// Row that shows or hides the rows below it.
struct PadDisclosureRow: View {
    let label: String
    var detail: String?
    var status: PadStatus?
    @Binding var isOpen: Bool

    var body: some View {
        Button { withAnimation(.snappy) { isOpen.toggle() } } label: {
            HStack(spacing: PadStyle.Space.medium) {
                PadRowLabel(text: label, detail: detail, status: status)
                Spacer(minLength: PadStyle.Space.medium)
                PadDisclosure(isOpen: isOpen)
            }
            .padRow()
        }
        .buttonStyle(.plain)
        .accessibilityValue(isOpen ? "Open" : "Closed")
    }
}
