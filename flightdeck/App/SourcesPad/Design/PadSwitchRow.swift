import SwiftUI

/// Something that is on or off.
struct PadSwitchRow: View {
    let label: String
    var detail: String?
    var status: PadStatus?
    @Binding var isOn: Bool

    var body: some View {
        Toggle(isOn: $isOn) { PadRowLabel(text: label, detail: detail, status: status) }
            .tint(PadTheme.accent)
            .padRow()
    }
}
