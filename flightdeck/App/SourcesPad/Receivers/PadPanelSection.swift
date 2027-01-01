import FlightDeckKit
import SwiftUI

/// The panel of the aircraft and the route in it.
struct PadPanelSection: View {
    @Bindable var controller: FlightDeckController

    @State private var notice: PadRouteNotice?

    var body: some View {
        let status = controller.panelStatus
        PadSection("Panel", note: "Altitudes and turns are not sent to the panel.") {
            PadPanelRouteNotice(controller: controller)
            connection(status).padRow()
            if status.receiver.routeControls {
                exchange(status)
            }
            if let notice {
                PadDivider()
                PadStatusLabel(status: notice.status, text: notice.text).padRow()
            }
        }
        .onChange(of: controller.panelSyncNote) { previous, report in
            if notice == PadRouteNotice.panelAnswer(previous) { notice = nil }
            if let answer = PadRouteNotice.panelAnswer(report) { notice = answer }
        }
    }

    @ViewBuilder
    private func exchange(_ status: PanelAndSurveillanceStatus) -> some View {
        PadDivider()
        PadSwitchRow(
            label: "Auto-sync from panel",
            detail: "Panel edits update this \(PadDevice.name) automatically. Nothing is sent to the panel automatically.",
            isOn: $controller.autoSyncPanelRoute
        )
        PadDivider()
        PadValueRow(
            label: "Route in the panel",
            value: status.panelWaypoints.isEmpty ? "Not received" : status.panelRoutePreview
        )
        ForEach(procedures(status), id: \.label) { procedure in
            PadDivider()
            PadValueRow(label: procedure.label, value: procedure.name)
        }
        PadDivider()
        PadMenuRow(
            label: "Send", detail: controller.panelTransferMode.explanation,
            selection: $controller.panelTransferMode
        ) {
            ForEach(PanelFlightPlanTransferMode.allCases) { Text($0.words).tag($0) }
        }
        PadDivider()
        PadActionRow(
            title: "Send the route to the panel",
            detail: controller.flightPlanWaypoints.isEmpty ? "There is no active route" : nil
        ) {
            let result = controller.sendRouteToPanel(controller.panelTransferMode)
            notice = controller.panelSendWarning == nil && !controller.waitingForPanel ? result : nil
        }
        .disabled(controller.flightPlanWaypoints.isEmpty)
        PadDivider()
        PadActionRow(title: "Get the route from the panel") { notice = controller.askPanelForRoute().notice }
    }

    private func connection(_ status: PanelAndSurveillanceStatus) -> PadStatusLabel {
        let name = status.panelModel.isEmpty ? "The panel" : status.panelModel
        guard controller.isPanelConnected else { return PadStatusLabel(status: .note, text: "Not connected") }
        if status.receiver.silent { return PadStatusLabel(status: .note, text: "No panel messages") }
        return status.panelAuthenticated
            ? PadStatusLabel(status: .good, text: "\(name) is connected")
            : PadStatusLabel(status: .caution, text: "\(name) has not accepted this \(PadDevice.name) yet")
    }

    private func procedures(_ status: PanelAndSurveillanceStatus) -> [(label: String, name: String)] {
        [
            ("Departure in the panel", status.panelDepartureTag), ("Arrival in the panel", status.panelArrivalTag),
            ("Approach in the panel", status.panelApproachTag),
        ].compactMap { label, name in name.map { (label, $0) } }
    }
}

extension PanelFlightPlanTransferMode {
    var words: String {
        switch self {
        case .enrouteFixesOnly: "Points only"
        case .garminGfpProcedures: "Points and procedures"
        }
    }

    var explanation: String {
        switch self {
        case .enrouteFixesOnly: "Accepted by every panel"
        case .garminGfpProcedures: "A panel refuses a procedure that differs from its own database"
        }
    }
}
