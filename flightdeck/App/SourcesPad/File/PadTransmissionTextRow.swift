#if FLIGHTDECK_STAGING
import SwiftUI
import UIKit

/// Text of a message that can be opened, selected and copied.
struct PadTransmissionTextRow: View {
    let title: String
    var detail: String?
    let text: String
    @State private var isOpen: Bool
    @State private var copied = false

    init(title: String, detail: String? = nil, text: String, startsOpen: Bool) {
        self.title = title
        self.detail = detail
        self.text = text
        _isOpen = State(initialValue: startsOpen)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: PadStyle.Space.medium) {
                Button { withAnimation(.snappy) { isOpen.toggle() } } label: {
                    HStack(spacing: PadStyle.Space.small) {
                        PadDisclosure(isOpen: isOpen)
                        PadRowLabel(text: title, detail: detail)
                    }
                    .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityValue(isOpen ? "Open" : "Closed")
                Button(copied ? "Copied" : "Copy") {
                    UIPasteboard.general.string = text
                    copied = true
                }
                .buttonStyle(.bordered)
                .accessibilityLabel(copied ? "Copied" : "Copy \(title)")
            }
            if isOpen {
                Text(text)
                    .font(.padCode)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(.top, PadStyle.Space.small)
            }
        }
        .padRow()
        .onChange(of: text) { copied = false }
    }
}
#endif
