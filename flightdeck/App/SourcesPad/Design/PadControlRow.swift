import SwiftUI

/// Label on the left and a control on the right, or below it when the text is large or the row is narrow.
struct PadControlRow<Control: View>: View {
    let label: String
    var detail: String?
    var status: PadStatus?
    @ViewBuilder let control: Control

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        Group {
            if textSize.isAccessibilitySize {
                stacked
            } else {
                ViewThatFits(in: .horizontal) {
                    beside
                    stacked
                }
            }
        }
        .padding(.horizontal, PadStyle.Space.large)
        .padding(.vertical, PadStyle.Space.tight)
        .frame(maxWidth: .infinity, minHeight: PadStyle.target, alignment: .leading)
    }

    private var beside: some View {
        HStack(spacing: PadStyle.Space.medium) {
            // The label may wrap, but not into a column of single words beside a wide control.
            name.frame(idealWidth: 96)
            Spacer(minLength: 0)
            control
        }
    }

    private var stacked: some View {
        VStack(alignment: .leading, spacing: 0) {
            name
            control.padding(.bottom, PadStyle.Space.small)
        }
    }

    private var name: some View {
        PadRowLabel(text: label, detail: detail, status: status)
            // Together with the margin of the row, the same as in rows without a control.
            .padding(.vertical, PadStyle.Space.small)
    }
}
