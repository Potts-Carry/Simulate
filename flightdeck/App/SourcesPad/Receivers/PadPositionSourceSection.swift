import FlightDeckKit
import SwiftUI

/// What the synthetic view takes position and attitude from.
struct PadPositionSourceSection: View {
    @Bindable var controller: FlightDeckController

    @State private var couldNotLevel = false

    var body: some View {
        let status = controller.panelStatus
        let sources = status.svsSources
        PadSection("Position and attitude") {
            PadStatusLabel(status: sources.isIncomplete ? .caution : .good, text: sources.text).padRow()
            PadDivider()
            PadMenuRow(
                label: "Attitude from", detail: controller.attitudeFusionMode.explanation,
                selection: $controller.attitudeFusionMode
            ) {
                ForEach(SvsAttitudeFusionMode.allCases) { Text($0.words).tag($0) }
            }
            // Only the motion sensors of this iPad need to be told how it is mounted.
            if status.imuActive {
                PadDivider()
                PadActionRow(
                    title: status.mountCaged ? "Set level again" : "Set this attitude as level",
                    detail: "While the wings and the nose are level, to allow for how the \(PadDevice.name) is mounted"
                ) {
                    couldNotLevel = !controller.cageAttitudeZero()
                }
            }
            if couldNotLevel {
                PadDivider()
                PadStatusLabel(status: .caution, text: "The attitude was not set as level").padRow()
            }
            if status.mountCaged {
                PadDivider()
                PadActionRow(title: "Use the standard mounting angle") {
                    couldNotLevel = false
                    controller.resetAttitudeCage()
                }
            }
            PadDivider()
            PadSwitchRow(
                label: "GPS and barometer of this \(PadDevice.name)", detail: "When neither the panel nor a receiver has a position",
                isOn: $controller.allowDeviceGnssFallback
            )
        }
    }
}

extension SvsAttitudeFusionMode {
    @MainActor var words: String {
        switch self {
        case .autoPanelThenImu: "Best available"
        case .panelPlusImuGyro: "Panel and this \(PadDevice.name)"
        case .ownImuPrimary: "This \(PadDevice.name)"
        }
    }

    @MainActor var explanation: String {
        switch self {
        case .autoPanelThenImu: "The panel or receiver, and this \(PadDevice.name) when they send no attitude"
        case .panelPlusImuGyro: "Smoother, for an \(PadDevice.name) that is fixed firmly to the panel or glareshield"
        case .ownImuPrimary: "Motion sensors, corrected in turns with the GPS track"
        }
    }
}
