import FlightDeckKit
import SwiftUI

/// Technical side of the connections, for setting them up and for finding out why one does not work.
struct PadConnectionDetails: View {
    let controller: FlightDeckController

    var body: some View {
        PadPage {
            PadSimulatorSection(controller: controller)
            PadPanelRelaySection(controller: controller)
            PadLinkChoiceSection(controller: controller)
            PadReceivedMessagesSection(controller: controller)
            #if FLIGHTDECK_STAGING
            PadConnextDevLogSection(controller: controller)
            #endif
        }
        .navigationTitle("Connection details")
        .navigationBarTitleDisplayMode(.inline)
    }
}
