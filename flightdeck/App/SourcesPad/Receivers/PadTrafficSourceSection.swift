import FlightDeckKit
import SwiftUI

/// Receivers of traffic, with what each of them delivers.
struct PadTrafficSourceSection: View {
    @Bindable var controller: FlightDeckController

    var body: some View {
        let status = controller.panelStatus
        PadSection("Traffic") {
            PadMetricGrid {
                PadMetric(label: "Shown", value: "\(status.shownTracks)", unit: "aircraft")
                PadMetric(label: "From the panel", value: "\(status.panelTracks)")
                PadMetric(label: "From the receiver", value: "\(status.hardwareAdsbTracks)")
                PadMetric(label: "From the internet", value: "\(status.internetAdsbTracks)")
            }
            .padRow()
            PadDivider()
            PadSwitchRow(
                label: "Panel", detail: controller.isGarminAccessoryConnected
                    ? controller.connectedAccessorySummary : "Over Bluetooth or USB. Not connected",
                isOn: Binding { controller.garminAccessoryEnabled } set: { controller.setGarminAccessoryEnabled($0) }
            )
            PadDivider()
            PadSwitchRow(
                label: "ADS-B receiver", detail: "Any that sends GDL 90 over Wi-Fi, such as Sentry, Stratux or SkyEcho",
                isOn: Binding { controller.isGdl90Listening } set: { _ in controller.toggleGdl90Listener() }
            )
            PadDivider()
            internet
            PadDivider()
            PadSwitchRow(
                label: "Send to Apple Vision Pro", detail: headset.text, status: headset.status,
                isOn: Binding { controller.cockpitFeedStreamEnabled } set: { controller.setCockpitFeedStreamEnabled($0) }
            )
        }
    }

    @ViewBuilder
    private var internet: some View {
        let state = Self.words(for: controller.internetTraffic)
        PadSwitchRow(
            label: "Internet traffic", detail: state.text, status: state.status,
            isOn: Binding { controller.internetAdsbEnabled } set: {
                controller.setInternetAdsbEnabled($0, persist: true)
            }
        )
        if controller.internetAdsbEnabled {
            PadDivider()
            PadAdjustRow(label: "Internet traffic within", value: "\(controller.internetAdsbRadiusNm) NM") { step in
                controller.internetAdsbRadiusNm = min(max(controller.internetAdsbRadiusNm + step * 20, 20), 200)
            }
        }
    }

    private var headset: (status: PadStatus?, text: String) {
        guard controller.cockpitFeedStreamEnabled else { return (nil, "Off") }
        let headsets = controller.cockpitFeedPeerCount
        if headsets > 0 { return (.good, headsets == 1 ? "Sending to 1 headset" : "Sending to \(headsets) headsets") }
        return controller.cockpitFeedSummary.hasKey
            ? (nil, "Looking for a headset with the same account")
            : (.caution, "Sign in first, on this \(PadDevice.name) and on the headset")
    }

    private static func words(for state: InternetTrafficState) -> (status: PadStatus?, text: String) {
        switch state {
        case .off: (nil, "Needs a connection")
        case .pausedAwayFromEarth: (nil, "Only on the map of the Earth")
        case .connecting: (nil, "Connecting")
        case .receiving: (nil, "Receiving. It arrives some seconds late, so do not use it to keep clear of aircraft.")
        case .noAnswer(nil): (.caution, "The traffic service does not answer")
        case .noAnswer(let last?): (.caution, "Nothing received since \(PadFormat.zulu(last))")
        }
    }
}

extension PanelAndSurveillanceStatus {
    /// Aircraft on the map, without duplicates and without this aircraft.
    var shownTracks: Int { max(totalTracks - omittedOwnshipTracks - dedupedGhostTracks, 0) }
}
