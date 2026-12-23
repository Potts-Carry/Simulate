import FlightDeckKit

/// Equipment of the saved aircraft, offered when the plan says something else.
struct PadFilingEquipmentOffer: Equatable {
    let aircraft: String
    /// The equipment as it would be transmitted.
    let encoded: String
    let equipment: AvionicsEquipment
}

extension PadFilingModel {
    var savedAircraft: UserVehicle? {
        controller.userVehicles.first { $0.id == record?.aircraftId }
    }

    /// The aircraft to open for editing. The first aircraft starts with what the plan already says.
    var aircraftToEdit: UserVehicle {
        var aircraft = savedAircraft ?? controller.selectedUserVehicle
        guard controller.userVehicles.isEmpty, let plan = record?.plan else { return aircraft }
        switch plan.aircraftId {
        case let .registration(tail):
            aircraft.identity.registration = tail
        case let .callsign(callsign, tail):
            aircraft.identity.registration = tail ?? ""
            aircraft.identity.defaultCallsign = callsign
        }
        aircraft.identity.aircraftType = plan.aircraftType
        aircraft.identity.wakeTurbulence = plan.wakeTurbulence
        aircraft.avionics = AvionicsEquipment(comNav: plan.equipment10a, surveillance: plan.surveillance10b)
        aircraft.sar = plan.supplementary.sar
        aircraft.sar.colorAndMarkings = plan.supplementary.colorAndMarkings
        return aircraft
    }

    /// The two are compared as transmitted, because the plan may leave out what does not work.
    func refreshEquipmentOffer(after previous: FlightPlanRecord?) {
        guard let state, let aircraft = savedAircraft else {
            equipmentOffer = nil
            return
        }
        if let previous, previous.aircraftId == state.record.aircraftId,
           previous.plan.equipment10a == state.record.plan.equipment10a,
           previous.plan.surveillance10b == state.record.plan.surveillance10b { return }
        let action = FlightPlanFormAction.setEquipment(
            comNav: aircraft.avionics.comNav, surveillance: aircraft.avionics.surveillance
        )
        guard let trial = try? FplBridge.planFormReduce(state, action: action),
              trial.encoded10a != state.encoded10a || trial.encoded10b != state.encoded10b else {
            equipmentOffer = nil
            return
        }
        equipmentOffer = PadFilingEquipmentOffer(
            aircraft: aircraft.identity.registration,
            encoded: "\(trial.encoded10a) / \(trial.encoded10b)",
            equipment: aircraft.avionics
        )
    }

    func acceptEquipmentOffer() {
        guard let equipment = equipmentOffer?.equipment else { return }
        send(.setEquipment(comNav: equipment.comNav, surveillance: equipment.surveillance), touching: .equipment)
    }
}
