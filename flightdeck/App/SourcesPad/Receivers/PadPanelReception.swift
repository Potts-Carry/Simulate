import FlightDeckKit
import SwiftUI

/// The list describes what was reported, without inferring power or installation.
struct PadPanelReception: View {
    let receiver: PanelReceiver

    var body: some View {
        if receiver.equipment != nil || !receiver.features.isEmpty {
            PadSection("Panel data") {
                if let equipment = receiver.equipment {
                    Text(equipment).font(.padBody).padRow()
                    if let status = receiver.equipmentStatus {
                        Text(status).font(.padBody).foregroundStyle(.secondary).padRow()
                    }
                }
                ForEach(receiver.features) { feature in
                    PadDivider()
                    PadValueRow(
                        label: feature.label, value: feature.detail,
                        status: feature.state == .live ? .good : nil
                    )
                }
            }
        }
    }
}
