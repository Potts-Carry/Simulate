import FlightDeckKit
import SwiftUI

/// Counts of what arrived, and the last route messages as they were sent.
struct PadReceivedMessagesSection: View {
    let controller: FlightDeckController

    var body: some View {
        let status = controller.panelStatus
        PadSection("Panel messages") {
            PadValueRow(label: "Panel", value: identity(status))
            PadDivider()
            PadValueRow(label: "Connection", value: Self.words(forPhase: status.panelPhase))
            PadDivider()
            PadValueRow(label: "Asked for its messages", value: status.panelRegistrationSent ? "Yes" : "No")
            PadDivider()
            PadValueRow(label: "Messages", value: "\(status.panelConnextRecords)")
            PadDivider()
            PadValueRow(label: "Position", value: "\(status.panelNmeaRxCount)")
            if let cabin = status.cabinPressureAltitudeFt {
                PadDivider()
                PadValueRow(label: "Cabin pressure altitude", value: String(format: "%.0f ft", cabin), detail: "Device sensor only")
            }
            if let own = controller.latestFrame?.ownship,
               own.altitudeMslM != nil || own.pressureAltitudeFt != nil {
                PadDivider()
                PadValueRow(
                    label: "Altitude",
                    value: Self.altitudeSummary(own),
                    detail: own.pressureAltitudeFt != nil ? "Baro is uncorrected 29.92 pressure altitude" : nil
                )
            }
            PadDivider()
            PadValueRow(
                label: "Attitude", value: "\(status.panelAhrsRxCount)",
                detail: status.panelAhrsFormatHex.isEmpty ? nil : "Format \(status.panelAhrsFormatHex)"
            )
            PadDivider()
            PadValueRow(label: "Traffic", value: "\(status.panelTrafficRxCount)")
            PadDivider()
            PadValueRow(label: "Routes received", value: "\(status.panelRouteRxCount)")
            PadDivider()
            PadValueRow(label: "Routes sent", value: "\(status.panelRouteTxCount)")
            if !status.panelLastFpnRaw.isEmpty {
                PadDivider()
                PadCodeRow(label: "Last route received", code: status.panelLastFpnRaw)
            }
            if !status.panelLastTxFpnRaw.isEmpty {
                PadDivider()
                PadCodeRow(label: "Last route sent", code: status.panelLastTxFpnRaw)
            }
        }
        PadSection("Traffic received") {
            PadValueRow(label: "From more than one source", value: "\(status.multiSourceTracks)")
            PadDivider()
            PadValueRow(label: "Duplicates left out", value: "\(status.dedupedGhostTracks)")
            PadDivider()
            PadValueRow(label: "This aircraft, left out", value: "\(status.omittedOwnshipTracks)")
            PadDivider()
            PadValueRow(label: "ADS-B receiver listens on port", value: String(controller.gdl90Port))
            PadDivider()
            PadValueRow(label: "Messages sent to Apple Vision Pro", value: "\(controller.cockpitFeedSummary.txPackets)")
        }
    }

    private func identity(_ status: PanelAndSurveillanceStatus) -> String {
        guard !status.panelModel.isEmpty else { return "Not identified" }
        return status.panelFirmware.isEmpty ? status.panelModel : "\(status.panelModel), version \(status.panelFirmware)"
    }

    private static func altitudeSummary(_ ownship: OwnshipSnapshot) -> String {
        var parts: [String] = []
        if let mslM = ownship.altitudeMslM, mslM.isFinite {
            parts.append(String(format: "%.0f ft MSL", mslM / 0.3048))
        }
        if let paFt = ownship.pressureAltitudeFt, paFt.isFinite {
            parts.append(String(format: "%.0f ft PA", paFt))
        }
        return parts.joined(separator: " · ")
    }

    /// Steps in which a panel accepts a device. A connection that does not come about stops at one.
    private static func words(forPhase phase: String) -> String {
        switch phase {
        case "disconnected": "Not connected"
        case "await_greeting": "Waiting for the panel to answer"
        case "await_handshake": "The panel answered"
        case "await_authorization": "Waiting for its question"
        case "await_acceptance": "Waiting to be accepted"
        case "await_capabilities": "Accepted, starting"
        case "authenticated": "Accepted"
        default: phase
        }
    }
}
