import FlightDeckKit

extension FlightType {
    var words: String {
        switch self {
        case .S: "Scheduled airline"
        case .N: "Unscheduled airline"
        case .G: "General aviation"
        case .M: "Military"
        case .D: "Defense VFR"
        case .X: "Other"
        }
    }
}

extension WakeTurbulenceCategory {
    var words: String {
        switch self {
        case .light: "Light"
        case .medium: "Medium"
        case .heavy: "Heavy"
        }
    }
}
