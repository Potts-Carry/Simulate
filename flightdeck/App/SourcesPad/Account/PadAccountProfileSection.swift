import FlightDeckKit
import SwiftUI

/// The pilot and the aircraft that new flight plans start with.
struct PadAccountProfileSection: View {
    let controller: FlightDeckController
    let onPilot: () -> Void
    let onAircraft: () -> Void

    var body: some View {
        PadSection("Pilot and aircraft") {
            pilot
            PadDivider()
            aircraft
        }
    }

    private var pilot: some View {
        let contact = controller.pilotProfile.contact
        let name = contact.fullName.trimmingCharacters(in: .whitespacesAndNewlines)
        let phone = contact.phone.trimmingCharacters(in: .whitespacesAndNewlines)
        let isComplete = !name.isEmpty && !phone.isEmpty
        return PadLinkRow(
            label: name.isEmpty ? "Pilot" : name,
            detail: isComplete
                ? [phone, contact.homeBase].filter { !$0.isEmpty }.joined(separator: ", ")
                : "Name and phone number are needed to file a flight plan",
            status: isComplete ? nil : .caution, action: onPilot
        )
    }

    private var aircraft: some View {
        let count = controller.userVehicles.count
        guard count > 0 else {
            return PadLinkRow(label: "Add an aircraft", detail: "None saved yet", action: onAircraft)
        }
        let selected = controller.selectedUserVehicle
        return PadLinkRow(
            label: [selected.identity.registration, selected.identity.aircraftType.displayCode]
                .filter { !$0.isEmpty }.joined(separator: ", "),
            detail: [
                selected.displayName.trimmingCharacters(in: .whitespacesAndNewlines),
                count == 1 ? "1 aircraft saved" : "\(count) aircraft saved",
            ].filter { !$0.isEmpty }.joined(separator: ", "),
            action: onAircraft
        )
    }
}
