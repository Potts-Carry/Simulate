import SwiftUI

/// Value beside its label, or below it when the value is a sentence or the text is large. Neither is
/// ever squeezed until words break.
struct PadReportValueRow: View {
    let label: String
    let value: String
    var detail: String?
    var opens = false

    var body: some View {
        HStack(spacing: PadStyle.Space.small) {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: PadStyle.Space.medium) {
                    PadRowLabel(text: label, detail: detail).fixedSize()
                    Spacer(minLength: PadStyle.Space.medium)
                    Text(value).font(.padValue).foregroundStyle(.secondary).fixedSize()
                }
                VStack(alignment: .leading, spacing: 2) {
                    Text(label).font(.padBody)
                    Text(value).font(.padValue).foregroundStyle(.secondary)
                    if let detail { Text(detail).font(.padNote).foregroundStyle(.secondary) }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if opens { PadDisclosure() }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }
}
