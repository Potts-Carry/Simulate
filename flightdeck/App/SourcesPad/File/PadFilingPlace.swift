import FlightDeckKit

/// A row of the filing form that a problem can belong to.
enum PadFilingPlace: Hashable {
    case field(PadFilingField)
    case signIn
    case rules, flightType, aircraftCount, wake, equipment
    case departureTime
    case survival
    /// Problems that concern several rows of a group stand at its head.
    case head(PadFilingGroup)

    /// Where a problem of the active plan is shown. The switch names every case, so that a new
    /// kind of problem does not compile until it has a place.
    init(_ field: ValidationField) {
        self = switch field {
        case .aircraftId: .field(.aircraftId)
        case .flightRules: .rules
        case .flightType: .flightType
        case .aircraftCount: .aircraftCount
        case .aircraftType: .field(.aircraftType)
        case .wakeTurbulence: .wake
        case .equipment10a, .surveillance10b: .equipment
        case .departure: .field(.departure)
        case .departureTime: .departureTime
        case .cruisingSpeed: .field(.speed)
        case .cruisingLevel: .field(.level)
        case .route: .field(.route)
        case .destination: .field(.destination)
        case .totalEet: .field(.totalEet)
        case .alternate1: .field(.alternate1)
        case .alternate2: .field(.alternate2)
        case .field18: .head(.other)
        case .field18Sts: .field(.entry(.sts))
        case .field18Pbn: .field(.entry(.pbn))
        case .field18Nav: .field(.entry(.nav))
        case .field18Com: .field(.entry(.com))
        case .field18Dat: .field(.entry(.dat))
        case .field18Sur: .field(.entry(.sur))
        case .field18Dep: .field(.entry(.dep))
        case .field18Dest: .field(.entry(.dest))
        case .field18Dof: .field(.entry(.dof))
        case .field18Reg: .field(.entry(.reg))
        case .field18Eet: .field(.entry(.eet))
        case .field18Sel: .field(.entry(.sel))
        case .field18Typ: .field(.entry(.typ))
        case .field18Code: .field(.entry(.code))
        case .field18Dle: .field(.entry(.dle))
        case .field18Opr: .field(.entry(.opr))
        case .field18Orgn: .field(.entry(.orgn))
        case .field18Per: .field(.entry(.per))
        case .field18Altn: .field(.entry(.altn))
        case .field18Ralt: .field(.entry(.ralt))
        case .field18Talt: .field(.entry(.talt))
        case .field18Rif: .field(.entry(.rif))
        case .field18Rmk: .field(.entry(.rmk))
        case .fuelEndurance: .field(.fuelEndurance)
        case .personsOnBoard: .field(.personsOnBoard)
        case .aircraftColor: .field(.aircraftColor)
        case .supplementalRemarks: .field(.supplementalRemarks)
        case .survivalEquipment: .survival
        case .pilotData: .head(.pilot)
        case .pilotName: .field(.pilotName)
        case .pilotPhone: .field(.pilotPhone)
        case .pilotHomeBase: .field(.pilotHomeBase)
        case .arrivalLocation: .field(.landingPlace)
        case .authentication: .signIn
        }
    }

    /// Where a problem of the standby plan is shown: on its own field when the standby route has
    /// one, otherwise at the head of the standby group.
    init(standby field: ValidationField) {
        if case let .field(active) = PadFilingPlace(field), let twin = active.standbyTwin {
            self = .field(twin)
        } else {
            self = .head(.standby)
        }
    }

    var field: PadFilingField? {
        if case let .field(field) = self { field } else { nil }
    }

    /// Group whose card shows this row. Entries of Item 18 that another value makes necessary are
    /// shown beside that value.
    func group(in state: FlightPlanFormState) -> PadFilingGroup {
        switch self {
        case .signIn: .status
        case .rules, .flightType, .aircraftCount, .wake, .equipment: .flight
        case .departureTime: .departure
        case .survival: .rescue
        case let .head(group): group
        case let .field(field): Self.group(of: field, in: state)
        }
    }

    private static func group(of field: PadFilingField, in state: FlightPlanFormState) -> PadFilingGroup {
        switch field {
        case .landingPlace: .status
        case .aircraftId, .aircraftType: .flight
        case .departure: .departure
        case .speed, .level, .route: .route
        case .destination, .totalEet, .alternate1, .alternate1Route, .alternate2, .alternate2Route: .destination
        case .fuelEndurance, .personsOnBoard: .fuel
        case .aircraftColor, .supplementalRemarks: .rescue
        case .pilotName, .pilotPhone, .pilotHomeBase, .pilotHomeBasePhone: .pilot
        case .standbyDeparture, .standbySpeed, .standbyLevel, .standbyRoute, .standbyDestination,
             .standbyTotalEet: .standby
        case let .entry(indicator): group(of: indicator, in: state)
        }
    }

    private static func group(
        of indicator: PadFilingIndicator, in state: FlightPlanFormState
    ) -> PadFilingGroup {
        switch indicator {
        case .typ where state.requiresTypField18: .flight
        case .reg where state.requiresRegField18 || state.record.plan.aircraftId.isCallsign: .flight
        case .dep where state.requiresDepField18: .departure
        case .dest where state.requiresDestField18, .altn where state.requiresAltnField18: .destination
        default: .other
        }
    }

    /// True when the pilot has not entered anything here yet.
    func isEmpty(in record: FlightPlanRecord) -> Bool {
        switch self {
        case let .field(field): field.stored(in: record).isEmpty
        case .departureTime: record.plan.departureSchedule.departureUtcUnix == nil
        case .flightType: record.plan.flightType == nil
        case .signIn, .rules, .aircraftCount, .wake, .equipment, .survival, .head: false
        }
    }
}
