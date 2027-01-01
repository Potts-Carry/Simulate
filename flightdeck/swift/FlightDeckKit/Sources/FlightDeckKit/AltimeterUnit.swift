import Foundation

/// Display preference only. The selected pressure belongs to the Rust session.
public enum AltimeterUnit: String, Sendable {
    case inHg
    case hpa

    /// Format the current selection or the initial preview.
    public func text(_ setting: HudAltimetry.Setting) -> String {
        pressure(setting.inHg, setting.hpa)
    }

    /// The offer and the station row always display the same detent.
    public func text(_ station: HudAltimetry.Station) -> String {
        pressure(station.inHg, station.hpa)
    }

    /// Format the field-elevation reference without changing the dial.
    public func text(_ field: HudAltimetry.Field) -> String {
        pressure(field.inHg, field.hpa)
    }

    /// Send the pilot's displayed detent in the chosen unit.
    public func accept(_ station: HudAltimetry.Station) -> (action: AltimeterAction, value: Int32)? {
        let detent = self == .hpa ? station.hpa : station.inHg * 100
        guard let value = Int32(exactly: detent.rounded()) else { return nil }
        return (self == .hpa ? .hectopascals : .inches, value)
    }

    private func pressure(_ inches: Double, _ hectopascals: Double) -> String {
        switch self {
        case .inHg: String(format: "%.2f inHg", inches)
        case .hpa: String(format: "%.0f hPa", hectopascals)
        }
    }
}
