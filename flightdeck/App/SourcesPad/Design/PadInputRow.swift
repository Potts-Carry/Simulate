import SwiftUI

/// Label on the left and typed text on the right, or below it when either is long.
struct PadInputRow<Input: View>: View {
    let label: String
    var detail: String?
    /// Text that needs the whole width.
    var isLong = false
    let onTap: () -> Void
    @ViewBuilder let input: Input

    @Environment(\.dynamicTypeSize) private var textSize
    /// Room that a long name or detail may not take from the text.
    @ScaledMetric private var inputWidth: CGFloat = 104

    var body: some View {
        Group {
            if isLong || textSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
                    PadRowLabel(text: label, detail: detail)
                    input
                }
            } else {
                HStack(spacing: PadStyle.Space.medium) {
                    PadRowLabel(text: label, detail: detail).layoutPriority(1)
                    input.multilineTextAlignment(.trailing).frame(minWidth: inputWidth)
                }
            }
        }
        .accessibilityElement(children: .contain)
        .padRow()
        .onTapGesture(perform: onTap)
    }
}
