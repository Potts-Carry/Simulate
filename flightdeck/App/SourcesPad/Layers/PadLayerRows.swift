import SwiftUI

/// A layer with a page of its own. The name opens the page, the switch works from here.
struct PadLayerPageSwitch: View {
    let name: String
    var detail: String?
    var status: PadStatus?
    @Binding var isOn: Bool
    let onOpen: () -> Void

    var body: some View {
        HStack(spacing: PadStyle.Space.medium) {
            Button(action: onOpen) {
                HStack(spacing: PadStyle.Space.small) {
                    PadRowLabel(text: name, detail: detail, status: status)
                        .padding(.vertical, PadStyle.Space.small)
                    PadDisclosure()
                    Spacer(minLength: 0)
                }
                .frame(minHeight: PadStyle.target)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityHint("Opens its options")
            Toggle(name, isOn: $isOn).labelsHidden().tint(PadTheme.accent)
        }
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.tight)
    }
}
