import FlightDeckKit
import SwiftUI

/// A panel that is reached over the network instead of Bluetooth or USB.
struct PadPanelRelaySection: View {
    @Bindable var controller: FlightDeckController

    var body: some View {
        PadSection("Panel over the network") {
            PadTextRow(
                label: "Address", detail: "Port \(String(controller.connextPort))", prompt: "Name or IP address",
                text: $controller.connextHost
            )
            .textInputAutocapitalization(.never)
            .keyboardType(.URL)
            PadDivider()
            PadActionRow(
                title: controller.isConnextConnected ? "Disconnect" : "Connect",
                role: controller.isConnextConnected ? .destructive : nil,
                action: controller.toggleConnextConnection
            )
        }
    }
}
