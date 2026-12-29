import SwiftUI

/// The symbol of a row and the text it belongs to. With text of an accessibility size the symbol goes
/// above: beside it, a large symbol runs into the words, or takes the width that long words need.
struct PadSymbolLabel<Symbol: View, Words: View>: View {
    @ViewBuilder let symbol: Symbol
    @ViewBuilder let words: Words

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        if textSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: PadStyle.Space.small) {
                symbol
                words
            }
        } else {
            HStack(alignment: .firstTextBaseline, spacing: PadStyle.Space.medium) {
                symbol.frame(width: PadPlanFindingRow.symbolWidth)
                words
            }
        }
    }
}
