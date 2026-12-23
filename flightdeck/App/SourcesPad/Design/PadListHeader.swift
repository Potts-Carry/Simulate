import SwiftUI

/// Title of a section in a system list, as `PadSection` writes it.
struct PadListHeader<Accessory: View>: View {
    let title: String
    @ViewBuilder let accessory: Accessory

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(title)
                .font(.padSection)
                .foregroundStyle(.primary)
                .accessibilityAddTraits(.isHeader)
            Spacer(minLength: PadStyle.Space.medium)
            accessory
                .font(.padDetail)
        }
        .textCase(nil)
    }
}

extension PadListHeader where Accessory == EmptyView {
    init(title: String) {
        self.init(title: title, accessory: { EmptyView() })
    }
}
