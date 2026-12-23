import FlightDeckKit
import SwiftUI

/// What Flight Service and ATC have said about the plan.
struct PadFilingServiceRows: View {
    let meta: FiledPlanMeta

    var body: some View {
        if let squawk = meta.beaconCode, !squawk.isEmpty {
            PadDivider()
            PadValueRow(label: "Squawk", value: squawk)
        }
        if meta.atcControlled || meta.sentToAtcAtUnix != nil {
            PadDivider()
            PadValueRow(
                label: "With ATC", value: meta.sentToAtcAtUnix.map { "since \(PadFormat.zulu($0))" } ?? "Yes",
                detail: meta.atcControlled ? "Changes go through the controller now" : nil
            )
        }
        if let departed = meta.actualDepartureUtc {
            PadDivider()
            PadValueRow(label: "Took off", value: PadFormat.zuluDay(departed))
        }
        if !meta.providerPlanId.isEmpty {
            PadDivider()
            PadValueRow(
                label: "Flight Service number", value: meta.providerPlanId,
                detail: "Filed \(PadFormat.zuluDay(meta.filedAtUnix))"
            )
        }
        ForEach(Array(meta.lastCodedMessages.enumerated()), id: \.offset) { _, message in
            PadDivider()
            Text(message)
                .font(.padCode)
                .textSelection(.enabled)
                .padRow()
                .accessibilityLabel("Message from Flight Service: \(message)")
        }
    }
}
