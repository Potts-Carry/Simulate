import FlightDeckKit
import SwiftUI

/// Which link the app takes flight data from and sends commands to.
struct PadLinkChoiceSection: View {
    @Bindable var controller: FlightDeckController

    var body: some View {
        PadSection("Link") {
            PadMenuRow(
                label: "Type of link", detail: controller.gcsState.receiverFamily.explanation,
                selection: Binding { controller.gcsState.receiverFamily } set: { controller.selectReceiverFamily($0) }
            ) {
                ForEach(AvionicsReceiverFamily.allCases) { Text($0.words).tag($0) }
            }
            PadDivider()
            PadMenuRow(label: "Flight data from", selection: $controller.sourceMode) {
                Text("Panel, receiver or this \(PadDevice.name)").tag(TelemetrySourceMode.connextLiveTcp)
                Text("ADS-B receiver on Wi-Fi").tag(TelemetrySourceMode.gdl90LiveUdp)
                // Chosen by opening a recording, not here.
                if controller.sourceMode == .kmlReplay { Text("A recorded track").tag(TelemetrySourceMode.kmlReplay) }
            }
        }
    }
}

extension AvionicsReceiverFamily {
    var words: String {
        switch self {
        case .wifiGdl90: "ADS-B receiver on Wi-Fi"
        case .usbAdsBStub: "ADS-B receiver on USB"
        case .sokolyGcsTcp: "Sokoly aircraft"
        }
    }

    var explanation: String {
        switch self {
        case .wifiGdl90: "Receives only"
        case .usbAdsBStub: "Not supported yet"
        case .sokolyGcsTcp: "Receives, and can send commands"
        }
    }
}
