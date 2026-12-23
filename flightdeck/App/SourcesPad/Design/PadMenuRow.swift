import SwiftUI

/// One of a few choices, in a menu.
struct PadMenuRow<Value: Hashable, Options: View>: View {
    let label: String
    var detail: String?
    var status: PadStatus?
    @Binding var selection: Value
    @ViewBuilder let options: Options

    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        // In one stack the label and the menu share the width evenly, which breaks the menu's text
        // over two lines although there is room for it.
        ViewThatFits(in: .horizontal) {
            row(isWrapping: false)
            row(isWrapping: true)
        }
    }

    private func row(isWrapping: Bool) -> some View {
        PadControlRow(label: label, detail: detail, status: status) {
            menu.fixedSize(horizontal: !isWrapping, vertical: false)
        }
    }

    private var menu: some View {
        Picker(label, selection: $selection) { options }
            .pickerStyle(.menu)
            .labelsHidden()
            .tint(PadTheme.accent)
            .frame(minHeight: PadStyle.target)
            // The menu brings its own margin. Without this, its text would not line up with
            // the values of other rows.
            .padding(textSize.isAccessibilitySize ? .leading : .trailing, -PadStyle.Space.medium)
    }
}
