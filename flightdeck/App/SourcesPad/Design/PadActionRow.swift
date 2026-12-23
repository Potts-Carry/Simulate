import SwiftUI

/// Text button that takes a row of its own.
struct PadActionRow: View {
    let title: String
    var detail: String?
    var role: ButtonRole?
    let action: () -> Void

    var body: some View {
        Button(role: role, action: action) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .font(.padBody)
                    .foregroundStyle(role == .destructive ? PadTheme.warning : PadTheme.accent)
                if let detail {
                    Text(detail).font(.padNote).foregroundStyle(.secondary)
                }
            }
            .multilineTextAlignment(.leading)
            .padRow()
        }
        .buttonStyle(.plain)
    }
}
