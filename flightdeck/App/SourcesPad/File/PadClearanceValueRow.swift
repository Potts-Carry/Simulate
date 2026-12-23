import FlightDeckKit
import SwiftUI

/// One element of a clearance, and how it differs from what was filed.
struct PadClearanceValueRow: View {
    let label: String
    let value: String
    var detail: String?
    var difference: String?

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let layout = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: PadStyle.Space.tight))
            : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium))
        VStack(alignment: .leading, spacing: PadStyle.Space.tight) {
            layout {
                Text(label).font(.padBody)
                if !textSize.isAccessibilitySize { Spacer(minLength: PadStyle.Space.medium) }
                VStack(alignment: textSize.isAccessibilitySize ? .leading : .trailing, spacing: 2) {
                    Text(value).font(.padValue)
                    if let detail { Text(detail).font(.padNote).foregroundStyle(.secondary) }
                }
                .multilineTextAlignment(textSize.isAccessibilitySize ? .leading : .trailing)
            }
            if let difference { PadStatusLabel(status: .caution, text: difference) }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }
}
