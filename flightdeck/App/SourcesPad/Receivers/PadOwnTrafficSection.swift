import FlightDeckKit
import SwiftUI

/// Keeps this aircraft from appearing as traffic beside itself.
struct PadOwnTrafficSection: View {
    let controller: FlightDeckController

    @State private var draft = ""

    private var isChanged: Bool { draft.trimmingCharacters(in: .whitespaces) != controller.manualOwnshipFilter }

    var body: some View {
        PadSection("This aircraft", note: "Its own ADS-B signal would otherwise appear as traffic next to it.") {
            PadSwitchRow(
                label: "Leave this aircraft out of the traffic", detail: controller.panelStatus.ownshipWords,
                isOn: Binding { controller.omitOwnshipAdsb } set: { controller.setOwnshipAdsbFilter(omit: $0) }
            )
            PadDivider()
            PadTextRow(
                label: "Tail number", detail: "Or its transponder address, if it is not recognized",
                prompt: "Automatic", text: $draft
            )
            .padCodeKeyboard()
            .onSubmit(apply)
            if isChanged {
                PadDivider()
                PadActionRow(title: draft.isEmpty ? "Recognize automatically" : "Use \(draft)", action: apply)
            }
        }
        .onAppear { draft = controller.manualOwnshipFilter }
    }

    private func apply() {
        draft = draft.trimmingCharacters(in: .whitespaces)
        controller.setOwnshipAdsbFilter(omit: controller.omitOwnshipAdsb, manualQuery: draft)
    }
}
