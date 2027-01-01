import FlightDeckKit
import SwiftUI

/// Where traffic, position and attitude come from, and the exchange with the panel.
struct PadReceiverAndDatumSheet: View {
    let controller: FlightDeckController

    @Environment(\.dismiss) private var dismiss

    private var isEarth: Bool { controller.primaryBody == .earth }

    var body: some View {
        NavigationStack {
            PadPage {
                if isEarth {
                    PadPositionSourceSection(controller: controller)
                    PadTrafficSourceSection(controller: controller)
                    PadOwnTrafficSection(controller: controller)
                    PadPanelSection(controller: controller)
                    PadPanelReception(receiver: controller.panelStatus.receiver)
                    PadFisBReception(controller: controller)
                    PadHeightReferenceSection(controller: controller)
                    #if FLIGHTDECK_STAGING
                    PadReceiverDiagnostics(controller: controller)
                    #endif
                    PadSection {
                        NavigationLink {
                            PadConnectionDetails(controller: controller)
                        } label: {
                            PadLinkLabel(
                                label: "Connection details", detail: "Simulators, network addresses, received messages"
                            )
                        }
                        .buttonStyle(.plain)
                    }
                } else {
                    PadLinkChoiceSection(controller: controller)
                }
            }
            .navigationTitle(isEarth ? "Receivers and panel" : "Connection")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                PadCloseItem { dismiss() }
            }
        }
        .padSheet()
    }
}
