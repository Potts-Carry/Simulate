import SwiftUI

/// Label on the left and a control on the right, or below it when the text is large.
struct PadControlRow<Control: View>: View {
    let label: String
    var detail: String?
    var status: PadStatus?
    @ViewBuilder let control: Control

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let layout = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: PadStyle.Space.small))
            : AnyLayout(HStackLayout(spacing: PadStyle.Space.medium))
        layout {
            PadRowLabel(text: label, detail: detail, status: status)
                // Together with the margin of the row, the same as in rows without a control.
                .padding(.vertical, PadStyle.Space.small)
            if !textSize.isAccessibilitySize { Spacer(minLength: PadStyle.Space.medium) }
            control
        }
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.tight)
        .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
    }
}
