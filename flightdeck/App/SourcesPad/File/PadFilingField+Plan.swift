import FlightDeckKit

extension PadFilingField {
    /// The value in the plan, in the form it is transmitted. Empty when there is none.
    func stored(in record: FlightPlanRecord) -> String {
        let plan = record.plan
        let standby = record.standby?.plan
        return switch self {
        case .aircraftId: plan.aircraftId.item7Code
        case .aircraftType: plan.aircraftType.displayCode
        case .departure: plan.departure?.icaoString ?? ""
        case .speed: plan.cruisingSpeed.icaoString
        case .level: plan.cruisingLevel.icaoString
        case .route: plan.routeRaw
        case .destination: plan.destination?.icaoString ?? ""
        case .totalEet: plan.totalEet?.hhmmString ?? ""
        case .alternate1: plan.alternate1?.icaoString ?? ""
        case .alternate1Route: record.alternate1Route?.routeRaw ?? ""
        case .alternate2: plan.alternate2?.icaoString ?? ""
        case .alternate2Route: record.alternate2Route?.routeRaw ?? ""
        case .fuelEndurance: plan.supplementary.fuelEndurance?.hhmmString ?? ""
        case .personsOnBoard: plan.supplementary.personsOnBoard
        case .aircraftColor: plan.supplementary.colorAndMarkings
        case .supplementalRemarks: plan.supplementary.supplementalRemarks ?? ""
        case .pilotName: plan.pilotData.fullName
        case .pilotPhone: plan.pilotData.phone
        case .pilotHomeBase: plan.pilotData.homeBase
        case .pilotHomeBasePhone: plan.pilotData.homeBasePhone ?? ""
        case .standbyDeparture: standby?.departure?.icaoString ?? ""
        case .standbySpeed: standby?.cruisingSpeed.icaoString ?? ""
        case .standbyLevel: standby?.cruisingLevel.icaoString ?? ""
        case .standbyRoute: standby?.routeRaw ?? ""
        case .standbyDestination: standby?.destination?.icaoString ?? ""
        case .standbyTotalEet: standby?.totalEet?.hhmmString ?? ""
        case .landingPlace: ""
        case .entry(.reg): Self.tailNumber(of: plan)
        case let .entry(indicator): indicator.value(in: plan.field18)
        }
    }

    /// A plan from another source may keep the tail number with the callsign.
    private static func tailNumber(of plan: IcaoFlightPlan) -> String {
        if let tail = plan.field18.reg, !tail.isEmpty { return tail }
        if case let .callsign(_, registration) = plan.aircraftId { return registration ?? "" }
        return ""
    }

    /// Change that stores `value`, or nil for a field that is not part of the plan.
    func change(to value: String, in record: FlightPlanRecord) -> FlightPlanFormAction? {
        let plan = record.plan
        switch self {
        case .aircraftId:
            if case let .callsign(_, registration) = plan.aircraftId {
                return .setAircraftId(.callsign(callsign: value, registration: registration))
            }
            return .setAircraftId(.registration(value))
        case .aircraftType: return .setAircraftType(code: value, typDescription: plan.field18.typ)
        case .departure: return .setDeparture(value)
        case .speed: return .setCruisingSpeed(value)
        case .level: return .setCruisingLevel(value)
        case .route: return .setRoute(value)
        case .destination: return .setDestination(value)
        case .totalEet: return .setTotalEet(value)
        case .alternate1: return .setAlternate1(value)
        case .alternate1Route: return .setAlternate1Route(value)
        case .alternate2: return .setAlternate2(value)
        case .alternate2Route: return .setAlternate2Route(value)
        case .fuelEndurance: return .setFuelEndurance(value)
        case .personsOnBoard: return .setPersonsOnBoard(value)
        case .aircraftColor: return .setAircraftColor(value)
        case .supplementalRemarks: return .setSupplementalRemarks(value)
        case .pilotName, .pilotPhone, .pilotHomeBase, .pilotHomeBasePhone: return pilotChange(to: value, in: plan)
        case .standbyDeparture: return .setStandbyDeparture(value)
        case .standbySpeed: return .setStandbyCruisingSpeed(value)
        case .standbyLevel: return .setStandbyCruisingLevel(value)
        case .standbyRoute: return .setStandbyRoute(value)
        case .standbyDestination: return .setStandbyDestination(value)
        case .standbyTotalEet: return .setStandbyTotalEet(value)
        case .landingPlace: return nil
        case let .entry(indicator): return .setField18Subfield(tag: indicator.rawValue, value: value)
        }
    }

    private func pilotChange(to value: String, in plan: IcaoFlightPlan) -> FlightPlanFormAction {
        var pilot = plan.pilotData
        switch self {
        case .pilotName: pilot.fullName = value
        case .pilotPhone: pilot.phone = value
        case .pilotHomeBase: pilot.homeBase = value
        default: pilot.homeBasePhone = value.isEmpty ? nil : value
        }
        return .setPilotContact(
            fullName: pilot.fullName, phone: pilot.phone,
            homeBase: pilot.homeBase, homeBasePhone: pilot.homeBasePhone
        )
    }
}
