import SwiftUI

/// Card that opens and closes. Closed, it is one row that says what is in it.
struct PadClosableCard<Summary: View, Content: View>: View {
    let title: String
    let isOpen: Bool
    /// The summary for VoiceOver.
    let spokenSummary: String
    let toggle: () -> Void
    @ViewBuilder let summary: Summary
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button { withAnimation(.snappy, toggle) } label: { header }
                .buttonStyle(.plain)
                .accessibilityAddTraits(.isHeader)
                .accessibilityValue(isOpen ? "Open" : "Closed, \(spokenSummary)")
                .accessibilityHint(isOpen ? "Closes the group" : "Opens the group")
            if isOpen {
                PadDivider()
                content
            }
        }
        .padCard()
    }

    private var header: some View {
        HStack(spacing: PadStyle.Space.medium) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.padSection)
                summary
            }
            .multilineTextAlignment(.leading)
            Spacer(minLength: PadStyle.Space.medium)
            PadDisclosure(isOpen: isOpen)
        }
        .padRow()
    }
}
