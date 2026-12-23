import Foundation

/// How far around the path terrain, airspace and advisories are looked at.
public enum PlanCorridor {
    /// Whole widths offered, in nautical miles.
    public static let widthsNm: [Double] = [2, 4, 8, 12, 20]
    public static let standardWidthNm = 8.0
    private static let widthKey = "sokoly.flightdeck.planCorridorWidthNm"

    /// The width the pilot chose last.
    static func savedWidthNm(in defaults: UserDefaults = .standard) -> Double {
        let saved = defaults.double(forKey: widthKey)
        return widthsNm.contains(saved) ? saved : standardWidthNm
    }

    static func save(widthNm: Double, in defaults: UserDefaults = .standard) {
        defaults.set(widthNm, forKey: widthKey)
    }
}
