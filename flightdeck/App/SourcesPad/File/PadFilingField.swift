import FlightDeckKit

/// Everything on the filing form that is typed.
enum PadFilingField: Hashable {
    case aircraftId, aircraftType
    case departure, speed, level, route
    case destination, totalEet
    case alternate1, alternate1Route, alternate2, alternate2Route
    case fuelEndurance, personsOnBoard
    case aircraftColor, supplementalRemarks
    case pilotName, pilotPhone, pilotHomeBase, pilotHomeBasePhone
    case standbyDeparture, standbySpeed, standbyLevel, standbyRoute, standbyDestination, standbyTotalEet
    /// Where the aircraft landed. Sent when an overdue plan is closed, not part of the plan.
    case landingPlace
    case entry(PadFilingIndicator)

    var kind: FilingTextKind {
        switch self {
        case .departure, .standbyDeparture: .departure
        case .destination, .standbyDestination, .alternate1, .alternate2: .aerodrome
        case .speed, .standbySpeed: .speed
        case .level, .standbyLevel: .level
        case .totalEet, .standbyTotalEet, .fuelEndurance: .duration
        case .personsOnBoard: .people
        case .aircraftColor, .supplementalRemarks, .pilotName, .pilotHomeBase, .pilotPhone, .pilotHomeBasePhone:
            .words
        case let .entry(indicator): indicator.keepsCase ? .words : .code
        case .aircraftId, .aircraftType, .route, .alternate1Route, .alternate2Route, .standbyRoute, .landingPlace:
            .code
        }
    }

    var isPhone: Bool { self == .pilotPhone || self == .pilotHomeBasePhone }

    var label: String {
        switch self {
        case .aircraftId: "Tail number"
        case .aircraftType: "Aircraft type"
        case .departure, .standbyDeparture: "From"
        case .speed, .standbySpeed: "Cruise speed"
        case .level, .standbyLevel: "Altitude"
        case .route, .standbyRoute: "Route"
        case .destination, .standbyDestination: "To"
        case .totalEet, .standbyTotalEet: "Time en route"
        case .alternate1: "Alternate"
        case .alternate2: "Second alternate"
        case .alternate1Route, .alternate2Route: "Route to the alternate"
        case .fuelEndurance: "Fuel on board"
        case .personsOnBoard: "People on board"
        case .aircraftColor: "Aircraft colors"
        case .supplementalRemarks: "Remarks for Flight Service"
        case .pilotName: "Name"
        case .pilotPhone: "Phone"
        case .pilotHomeBase: "Home base"
        case .pilotHomeBasePhone: "Home base phone"
        case .landingPlace: "Landed at"
        case let .entry(indicator): indicator.label
        }
    }

    /// What an empty field says.
    var prompt: String {
        switch self {
        case .totalEet, .standbyTotalEet, .fuelEndurance: "h:mm"
        case .alternate1, .alternate2: "None"
        case .route, .standbyRoute, .alternate1Route, .alternate2Route: "Direct"
        case .supplementalRemarks, .pilotHomeBasePhone: "Optional"
        case .landingPlace: "Airport or place"
        case let .entry(indicator): indicator.example
        default: "Required"
        }
    }

    /// Text that needs the whole width and may take several lines.
    var isLong: Bool {
        switch self {
        case .route, .standbyRoute, .alternate1Route, .alternate2Route, .aircraftColor, .supplementalRemarks: true
        case let .entry(indicator):
            switch indicator {
            case .rmk, .sts, .nav, .com, .dat, .sur, .dep, .dest, .eet, .typ, .dle, .opr, .altn, .rif: true
            case .pbn, .dof, .reg, .sel, .code, .orgn, .per, .ralt, .talt: false
            }
        default: false
        }
    }

    /// Text can be stored while it is still being written. A number cannot: its first digits are
    /// already another valid number.
    var savesWhileTyping: Bool { kind == .code || kind == .words }

    /// The plan stores nothing for a value it cannot use, so the field compares what comes back.
    var isReadBack: Bool {
        switch kind {
        case .departure, .aerodrome, .speed, .level, .levelOrVfrAltitude, .duration: true
        case .people, .code, .words: false
        }
    }

    /// The field of the standby route with the same meaning.
    var standbyTwin: PadFilingField? {
        switch self {
        case .departure: .standbyDeparture
        case .speed: .standbySpeed
        case .level: .standbyLevel
        case .route: .standbyRoute
        case .destination: .standbyDestination
        case .totalEet: .standbyTotalEet
        default: nil
        }
    }
}
