import Foundation

/// Translates between what a pilot writes and what the flight plan stores.
///
/// Everything `shown` returns can be typed back in, and so can the ICAO form itself.
enum PadFilingFormat {
    enum Kind: Equatable {
        case aerodrome(canFileInFlight: Bool)
        case speed, level, duration, people, phone
        /// Codes, sent in capitals.
        case code
        case words
    }

    enum Reading: Equatable {
        case value(String)
        case problem(String)
    }

    static func shown(_ stored: String, as kind: Kind) -> String {
        switch kind {
        case .speed:
            guard stored.first == "N", let knots = Int(stored.dropFirst()) else { return stored }
            return String(knots)
        case .level:
            guard let hundreds = Int(stored.dropFirst()) else { return stored }
            switch stored.first {
            case "A": return (hundreds * 100).formatted(.number.locale(Locale(identifier: "en_US")))
            case "F": return String(format: "FL%03d", hundreds)
            default: return stored
            }
        case .duration:
            guard stored.count == 4, let hours = Int(stored.prefix(2)) else { return stored }
            return "\(hours):\(stored.suffix(2))"
        default:
            return stored
        }
    }

    /// Unit of `shown`, which carries none when the text names its own.
    static func unit(of shown: String, as kind: Kind) -> String? {
        guard !shown.isEmpty, shown.allSatisfy({ $0.isNumber || $0 == "," }) else { return nil }
        switch kind {
        case .speed: return "kt"
        case .level: return "ft"
        default: return nil
        }
    }

    /// `shown` without the comma, which would stay at its place while digits around it change.
    static func editable(_ shown: String, as kind: Kind) -> String {
        kind == .level ? shown.filter { $0 != "," } : shown
    }

    /// Reads what was typed. Empty text is a value: it clears the field.
    static func read(_ text: String, as kind: Kind, allowsVfrAltitude: Bool = false) -> Reading {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return .value("") }
        switch kind {
        case .words, .phone: return .value(trimmed)
        case .code: return .value(trimmed.uppercased())
        case let .aerodrome(canFileInFlight): return aerodrome(trimmed.uppercased(), canFileInFlight)
        case .speed: return speed(compact(trimmed, dropping: "KT"))
        case .level: return level(compact(trimmed, dropping: "FT"), allowsVfrAltitude)
        case .duration: return duration(trimmed)
        case .people: return people(trimmed.uppercased())
        }
    }

    private static func compact(_ text: String, dropping unit: String) -> String {
        let compact = text.uppercased().filter { !$0.isWhitespace && $0 != "," }
        return compact.hasSuffix(unit) ? String(compact.dropLast(unit.count)) : compact
    }

    private static func isDigits(_ text: some StringProtocol, _ count: ClosedRange<Int>) -> Bool {
        count.contains(text.count) && text.utf8.allSatisfy { (48...57).contains($0) }
    }

    private static func aerodrome(_ text: String, _ canFileInFlight: Bool) -> Reading {
        if text == "AFIL" {
            return canFileInFlight ? .value(text) : .problem("Only a departure can be filed in flight.")
        }
        let isPlain = text.utf8.allSatisfy { (65...90).contains($0) || (48...57).contains($0) }
        // Two to five characters name an airport or fix. Longer codes are a bearing and distance
        // from a fix, or latitude and longitude.
        let isKnownLength = (2...5).contains(text.count) || (9...11).contains(text.count)
        guard isPlain, isKnownLength else {
            return .problem("Write an airport code such as KEWR, or ZZZZ if it has none.")
        }
        return .value(text)
    }

    private static func speed(_ text: String) -> Reading {
        let hint = Reading.problem("Write knots, as in 115, or a Mach number, as in M084.")
        if text.first == "M" {
            let digits = text.dropFirst().filter { $0 != "." }
            guard isDigits(digits, 2...3), let mach = Int(digits), mach > 0 else { return hint }
            return .value(String(format: "M%03d", mach))
        }
        let isMetric = text.first == "K"
        let digits = isMetric || text.first == "N" ? text.dropFirst() : Substring(text)
        guard isDigits(digits, 1...4), let value = Int(digits), value > 0 else { return hint }
        guard isMetric || value <= 3700 else { return .problem("Write a speed up to 3,700 kt.") }
        return .value(String(format: isMetric ? "K%04d" : "N%04d", value))
    }

    private static func level(_ text: String, _ allowsVfrAltitude: Bool) -> Reading {
        let hint = Reading.problem("Write feet, as in 5,500, a flight level, as in FL210, or VFR.")
        if text == "VFR" { return .value(text) }
        if text.hasPrefix("VFR/") {
            guard allowsVfrAltitude else { return .problem("Only an IFR plan can have a VFR altitude.") }
            return isDigits(text.dropFirst(4), 3...3) ? .value(text) : .problem("Write hundreds of feet, as in VFR/055.")
        }
        if text.hasPrefix("FL") || text.first == "F" {
            let digits = text.drop { $0.isLetter }
            return isDigits(digits, 2...3) ? flightLevel(Int(digits) ?? 0) : hint
        }
        if text.first == "A" {
            guard isDigits(text.dropFirst(), 3...3), let hundreds = Int(text.dropFirst()) else { return hint }
            return altitude(hundreds)
        }
        if text.first == "M" || text.first == "S" {
            return isDigits(text.dropFirst(), 4...4) ? .value(text) : hint
        }
        guard isDigits(text, 3...5), let number = Int(text) else { return hint }
        // Three digits are hundreds of feet, as pilots and the ICAO form write them.
        if text.count == 3 { return number < 180 ? altitude(number) : flightLevel(number) }
        guard number % 100 == 0 else { return .problem("Write whole hundreds of feet, as in 5,500.") }
        return number < 18_000 ? altitude(number / 100) : flightLevel(number / 100)
    }

    private static func altitude(_ hundreds: Int) -> Reading {
        guard hundreds > 0 else { return .problem("Write an altitude above 0 ft.") }
        guard hundreds < 180 else { return .problem("From 18,000 ft, write a flight level, as in FL210.") }
        return .value(String(format: "A%03d", hundreds))
    }

    private static func flightLevel(_ level: Int) -> Reading {
        guard level >= 180 else { return .problem("Below 18,000 ft, write feet, as in 5,500.") }
        return .value(String(format: "F%03d", level))
    }

    private static func duration(_ text: String) -> Reading {
        let parts = text.split(separator: ":", omittingEmptySubsequences: false)
        let digits = parts.count == 2 && isDigits(parts[0], 1...2) && isDigits(parts[1], 2...2)
            ? parts.joined() : text
        guard isDigits(digits, 3...4), let minutes = Int(digits.suffix(2)), minutes < 60,
              let hours = Int(digits.dropLast(2)) else {
            return .problem("Write hours and minutes, as in 1:15.")
        }
        return .value(String(format: "%02d%02d", hours, minutes))
    }

    private static func people(_ text: String) -> Reading {
        if text == "TBN" { return .value(text) }
        guard isDigits(text, 1...4), let count = Int(text), count > 0 else {
            return .problem("Write a number, or TBN if it is not known yet.")
        }
        return .value(String(count))
    }
}
