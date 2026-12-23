import SwiftUI

/// Several of a few things, chosen in a menu that stays open.
struct PadChecklistRow: View {
    let label: String
    let items: [PadChecklistItem]

    private var chosen: String {
        let names = items.filter(\.isOn).map(\.name)
        return names.isEmpty ? "None" : names.joined(separator: ", ")
    }

    var body: some View {
        PadControlRow(label: label) {
            Menu {
                ForEach(items) { item in
                    Toggle(item.name, isOn: Binding { item.isOn } set: { _ in item.toggle() })
                }
                .menuActionDismissBehavior(.disabled)
            } label: {
                HStack(spacing: PadStyle.Space.tight) {
                    Text(chosen).multilineTextAlignment(.trailing)
                    Image(systemName: "chevron.up.chevron.down").font(.footnote).accessibilityHidden(true)
                }
                .font(.padBody)
                .frame(minHeight: PadStyle.target)
            }
            .tint(PadTheme.accent)
            .accessibilityLabel(label)
            .accessibilityValue(chosen)
        }
    }
}
