import SwiftUI

/// Whether equipment that is on board works.
struct PadConditionRow: View {
    let label: String
    var detail: String?
    let works: Bool
    let onChange: (Bool) -> Void

    var body: some View {
        PadMenuRow(
            label: label, detail: works ? detail : "Left out of flight plans", status: works ? nil : .caution,
            selection: Binding { works } set: { onChange($0) }
        ) {
            Text("Working").tag(true)
            Text("Inoperative").tag(false)
        }
    }
}
