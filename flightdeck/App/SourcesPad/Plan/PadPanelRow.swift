import SwiftUI

/// Panel instructions stay separate from editable route points.
struct PadPanelRow: View {
    let text: String
    let stale: Bool

    var body: some View {
        Text(text)
            .font(.padDetail.weight(.semibold))
            .foregroundStyle(stale ? PadTheme.disabled : PadTheme.plan)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.horizontal, PadStyle.Space.large)
            .padding(.vertical, PadStyle.Space.small)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(.regularMaterial)
    }
}
