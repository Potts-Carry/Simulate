import FlightDeckKit
import SwiftUI

/// One code with its meaning and where it is defined.
struct PadIcaoCodeRow: View {
    let doc: IcaoCodeDoc

    @Environment(\.dynamicTypeSize) private var textSize
    @ScaledMetric private var codeWidth: CGFloat = 72

    var body: some View {
        let layout = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: PadStyle.Space.tight))
            : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium))
        layout {
            Text(doc.code)
                .font(.padValue.weight(.semibold))
                .frame(width: textSize.isAccessibilitySize ? nil : codeWidth, alignment: .leading)
            VStack(alignment: .leading, spacing: 2) {
                Text(doc.title).font(.padBody)
                Text(doc.detail).font(.padNote).foregroundStyle(.secondary)
                Text(doc.reference).font(.padNote).foregroundStyle(.tertiary)
            }
        }
        .padRow()
        .accessibilityElement(children: .combine)
    }
}
