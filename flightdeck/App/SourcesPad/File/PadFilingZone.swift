import Foundation

/// Time zone in which the departure time is entered. The plan always stores UTC.
struct PadFilingZone: Hashable, Identifiable {
    let identifier: String
    let name: String

    var id: String { identifier }
    var timeZone: TimeZone { TimeZone(identifier: identifier) ?? .gmt }
    var isUtc: Bool { self == .utc }

    static let utc = PadFilingZone(identifier: "UTC", name: "UTC")

    private static let common = [
        PadFilingZone(identifier: "America/New_York", name: "New York"),
        PadFilingZone(identifier: "America/Chicago", name: "Chicago"),
        PadFilingZone(identifier: "America/Denver", name: "Denver"),
        PadFilingZone(identifier: "America/Phoenix", name: "Phoenix"),
        PadFilingZone(identifier: "America/Los_Angeles", name: "Los Angeles"),
        PadFilingZone(identifier: "America/Anchorage", name: "Anchorage"),
        PadFilingZone(identifier: "Pacific/Honolulu", name: "Honolulu"),
        PadFilingZone(identifier: "America/Puerto_Rico", name: "San Juan"),
        PadFilingZone(identifier: "Pacific/Guam", name: "Guam"),
        PadFilingZone(identifier: "America/Halifax", name: "Halifax"),
        PadFilingZone(identifier: "Europe/London", name: "London"),
        PadFilingZone(identifier: "Europe/Berlin", name: "Berlin"),
        PadFilingZone(identifier: "Asia/Tokyo", name: "Tokyo"),
    ]

    /// Zones to choose from, always including the selected one and the one of this device.
    @MainActor static func choices(including selected: PadFilingZone) -> [PadFilingZone] {
        let device = PadFilingZone(identifier: TimeZone.current.identifier, name: "This \(PadDevice.name)")
        var choices = [utc] + common
        for zone in [device, selected] where !choices.contains(where: { $0.identifier == zone.identifier }) {
            choices.append(zone)
        }
        return choices
    }

    /// Zone with this identifier or, failing that, this offset. Plans from other sources may carry
    /// a label no device knows.
    init(label: String, offsetMinutes: Int, at date: Date) {
        let plain = label.trimmingCharacters(in: .whitespacesAndNewlines)
        if offsetMinutes == 0, ["", "UTC", "Z", "GMT"].contains(plain.uppercased()) {
            self = .utc
            return
        }
        let seconds = offsetMinutes * 60
        let known = Self.common.first { $0.identifier == plain }
            ?? (TimeZone(identifier: plain) == nil
                ? Self.common.first { $0.timeZone.secondsFromGMT(for: date) == seconds } : nil)
        let fallback = TimeZone(identifier: plain) ?? TimeZone(secondsFromGMT: seconds) ?? .gmt
        self = known ?? PadFilingZone(identifier: fallback.identifier, name: plain.isEmpty ? "Local" : plain)
    }

    init(identifier: String, name: String) {
        self.identifier = identifier
        self.name = name
    }

    /// Difference from UTC, as in "UTC−5".
    func offset(at date: Date) -> String {
        let minutes = timeZone.secondsFromGMT(for: date) / 60
        guard minutes != 0 else { return "UTC" }
        let hours = abs(minutes) / 60
        let rest = abs(minutes) % 60
        let amount = rest == 0 ? "\(hours)" : String(format: "%d:%02d", hours, rest)
        return "UTC\(minutes < 0 ? "−" : "+")\(amount)"
    }
}
