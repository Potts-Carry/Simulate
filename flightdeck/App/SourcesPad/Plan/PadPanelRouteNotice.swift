import FlightDeckKit
import SwiftUI

/// The same actions stay available on the map, in the open plan and in Receivers.
struct PadPanelRouteNotice: View {
    let controller: FlightDeckController

    @State private var sendFailure: String?

    var body: some View {
        if let problem = controller.panelRouteProblem {
            PadMapNotice { PadStatusLabel(status: .caution, text: problem) }
        }
        if let failure = sendFailure {
            PadMapNotice {
                PadStatusLabel(status: .caution, text: failure)
            } actions: {
                Button("Dismiss") { sendFailure = nil }
            }
        }
        if let warning = controller.panelSendWarning {
            PadMapNotice {
                Text(warning).font(.padDetail).fixedSize(horizontal: false, vertical: true)
            } actions: {
                Button("Cancel") {
                    sendFailure = nil
                    controller.cancelPanelSend()
                }
                Button("Send") {
                    sendFailure = nil
                    if case let .failed(reason) = controller.attemptPanelSend(deviceName: PadDevice.name, confirming: true) {
                        sendFailure = reason
                    }
                }
            }
        } else if controller.waitingForPanel {
            PadMapNotice {
                Text("Waiting for panel").font(.padDetail)
            } actions: {
                if controller.panelChoice {
                    Button("Keep mine") { controller.keepMyRoute() }
                    Button("Use panel's") { controller.usePanelRoute() }
                        .disabled(!controller.panelAnswerAvailable)
                }
            }
        } else if controller.canUndoPanelClear {
            PadMapNotice {
                Text("Panel cleared the route.").font(.padDetail)
            } actions: {
                Button("Undo") { _ = controller.undoFlightPlanEdit() }
            }
        }
    }
}

/// A point comes back with its original restrictions when the panel restores it.
struct PadPanelSetAside: View {
    let points: [FlightPlanWaypoint]

    var body: some View {
        if !points.isEmpty {
            PadSection("Set aside", note: "These points return if the panel adds them again this flight.") {
                ForEach(points) { point in
                    PadValueRow(label: point.ident, value: Self.detail(point))
                }
            }
        }
    }

    static func detail(_ point: FlightPlanWaypoint) -> String {
        var parts = [point.name, PadRouteWords.altitudeAndTurn(point)]
        if let time = point.totUtcS {
            parts.append(FlightDeckController.clock(utcS: time, isLocal: false))
        }
        if point.altitudeConstraint.isAssigned { parts.append("EFB only") }
        return parts.filter { !$0.isEmpty }.joined(separator: " · ")
    }
}
