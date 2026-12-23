import FlightDeckKit

/// Words for the codes the airspace data uses.
enum PadAirspaceWords {
    /// Altitudes as they read after a comma: "surface to 7,000 ft MSL".
    static func continued(_ words: String) -> String { words.prefix(1).lowercased() + words.dropFirst() }

    static func kind(classCode: String, localType: String) -> String {
        switch localType.uppercased() {
        case "ALERT": return "Alert area"
        case "RESTRICTED": return "Restricted area"
        case "PROHIBITED": return "Prohibited area"
        case "WARNING": return "Warning area"
        default: break
        }
        switch classCode.uppercased() {
        case "B", "C", "D": return "Class \(classCode.uppercased())"
        case "E": return "Class E" + classEPart(localType)
        case "R": return "Restricted area"
        case "P": return "Prohibited area"
        case "W": return "Warning area"
        case "A": return localType.uppercased().hasPrefix("CLASS") ? "Class A" : "Alert area"
        case "MOA": return "Military operations area"
        case "NSA": return "National security area"
        case "TFR": return "Temporary flight restriction"
        case "ADIZ": return "Air defense identification zone"
        case "SFRA": return "Special flight rules area"
        case "FRZ": return "Flight restricted zone"
        case "ARTCC": return "En route center area"
        case "FIR": return "Flight information region"
        case "UIR": return "Upper flight information region"
        default: return classCode
        }
    }

    private static func classEPart(_ localType: String) -> String {
        switch localType.uppercased() {
        case "CLASS_E2": " down to the surface"
        case "CLASS_E3", "CLASS_E4": " extension down to the surface"
        case "CLASS_E5": " above the surface"
        case "CLASS_E6": " en route"
        default: ""
        }
    }

    /// Published times of use; `nil` when the data has none.
    static func hours(_ published: String) -> String? {
        if isContinuous(published) { return "At all hours" }
        if published.isEmpty { return nil }
        guard published.uppercased().hasPrefix("NOTAM") else { return published }
        // Part-time class D and E: the rule leaves the hours to the Chart Supplement.
        return published.localizedCaseInsensitiveContains("legal description")
            ? "Part time, see the Chart Supplement" : "When announced by NOTAM"
    }

    static func isContinuous(_ hours: String) -> Bool {
        let hours = hours.uppercased()
        return hours.hasPrefix("H24") || hours == "CONTINUOUS"
    }
}

extension InspectedAirspace {
    var kindTitle: String { PadAirspaceWords.kind(classCode: classCode, localType: localType) }

    var hoursInWords: String? { PadAirspaceWords.hours(hours) }

    var isFlightRestriction: Bool { classCode.uppercased() == "TFR" }

    /// Whether a temporary restriction applies now. Unclear times count against the pilot, not for them.
    var restrictionState: (status: PadStatus, text: String)? {
        guard isFlightRestriction else { return nil }
        return switch localType.uppercased() {
        case "ACTIVE": (.stop, "Active now")
        case "SCHEDULED": (.caution, "Not active yet")
        case "STALE": (.caution, "Old data, may be active")
        default: (.caution, "Times are in the NOTAM, may be active")
        }
    }

    var remarkLines: [String] {
        remarks.split(separator: "\n")
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
    }
}
