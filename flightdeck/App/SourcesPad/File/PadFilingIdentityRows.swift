import FlightDeckKit
import SwiftUI

/// Whether the flight is known by its tail number or by a callsign, and both names.
struct PadFilingIdentityRows: View {
    let model: PadFilingModel
    let state: FlightPlanFormState
    let focus: FocusState<PadFilingField?>.Binding

    private var isCallsign: Bool { state.record.plan.aircraftId.isCallsign }
    private var aircraft: VehicleIdentity {
        (model.savedAircraft ?? model.controller.selectedUserVehicle).identity
    }

    var body: some View {
        PadMenuRow(label: "Known to ATC by", selection: usesCallsign) {
            Text("Tail number").tag(false)
            Text("Callsign").tag(true)
        }
        PadDivider()
        PadFilingTextRow(
            model: model, field: .aircraftId, focus: focus, label: isCallsign ? "Callsign" : "Tail number"
        )
        if isCallsign || state.requiresRegField18 {
            PadDivider()
            PadFilingTextRow(model: model, field: .entry(.reg), focus: focus)
            let tail = aircraft.registration
            if !tail.isEmpty, model.text(of: .entry(.reg)).isEmpty {
                PadDivider()
                PadActionRow(title: "Use \(tail)") { setTail(tail) }
            }
        }
    }

    private func setTail(_ tail: String) {
        model.send(
            .setField18Subfield(tag: PadFilingIndicator.reg.rawValue, value: tail), touching: .field(.entry(.reg))
        )
    }

    private var usesCallsign: Binding<Bool> {
        Binding { isCallsign } set: { usesCallsign in
            guard usesCallsign != isCallsign else { return }
            let current = state.record.plan.aircraftId.item7Code
            let tail = PadFilingField.entry(.reg).stored(in: state.record)
            if usesCallsign {
                // The tail number is still needed, because a callsign does not name an aircraft. It
                // moves to its own entry, where it can be seen and changed.
                if tail.isEmpty, !current.isEmpty { setTail(current) }
                model.send(.setAircraftId(.callsign(callsign: aircraft.defaultCallsign ?? "", registration: nil)))
                if aircraft.defaultCallsign?.isEmpty ?? true { focus.wrappedValue = .aircraftId }
            } else {
                model.send(.setAircraftId(.registration(tail.isEmpty ? aircraft.registration : tail)))
            }
        }
    }
}
