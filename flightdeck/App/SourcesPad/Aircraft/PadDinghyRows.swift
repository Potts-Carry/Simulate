import FlightDeckKit
import SwiftUI

/// Dinghies on board: how many, for how many people, covered or not, and their color.
struct PadDinghyRows: View {
    let dinghies: Dinghies?
    let onChange: (Dinghies?) -> Void

    /// Stored text loses a space at its end, so the field keeps what is being typed.
    @State private var color = ""

    var body: some View {
        PadSwitchRow(label: "Dinghies", isOn: Binding { dinghies != nil } set: { onChange($0 ? Dinghies() : nil) })
        if let dinghies {
            PadDivider()
            PadAdjustRow(label: "Number of dinghies", value: "\(dinghies.count)") { step in
                change { $0.count = UInt8(min(max(Int($0.count) + step, 1), 99)) }
            }
            PadDivider()
            PadAdjustRow(label: "Places in all of them", value: "\(dinghies.capacity)") { step in
                change { $0.capacity = UInt16(min(max(Int($0.capacity) + step, 1), 999)) }
            }
            PadDivider()
            PadSwitchRow(
                label: "Covered", isOn: Binding { dinghies.covered } set: { covered in change { $0.covered = covered } }
            )
            PadDivider()
            PadTextRow(label: "Dinghy color", prompt: "Required", text: Binding(get: { color }, set: write))
                .padCodeKeyboard()
                .onAppear { color = dinghies.color }
                .onChange(of: dinghies.color) { _, stored in if stored != trimmed(color) { color = stored } }
        }
    }

    private func write(_ text: String) {
        color = String(text.uppercased().filter { ("A"..."Z").contains($0) || $0 == " " }.prefix(20))
        guard trimmed(color) != dinghies?.color else { return }
        change { $0.color = trimmed(color) }
    }

    private func trimmed(_ text: String) -> String { text.trimmingCharacters(in: .whitespaces) }

    private func change(_ edit: (inout Dinghies) -> Void) {
        guard var next = dinghies else { return }
        edit(&next)
        onChange(next)
    }
}
