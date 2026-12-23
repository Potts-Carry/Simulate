import FlightDeckKit
import Foundation

/// A briefing item together with where the planned flight meets it, and the words for both.
///
/// The tour card, the detail sheet, the answers and the voice all take their words from here, so
/// that one fact always reads the same.
struct PadBriefingEntry: Identifiable {
    let item: BriefingAttentionItem
    /// `nil` when the item could not be compared with the route.
    let route: BriefingProjectedItem?
    /// What is left to use at the item's airport, for departure and destination only.
    let runways: BriefingRunwayAdequacy?

    var id: String { item.id }
    var status: PadStatus { item.severity.status }
}

extension FlightDeckController {
    func briefingEntry(_ id: String) -> PadBriefingEntry? {
        let route = projectedBriefingItem(for: id)
        guard let item = route?.item ?? activeBriefing?.attentionItems.first(where: { $0.id == id }) else { return nil }
        return PadBriefingEntry(item: item, route: route, runways: briefingRunwayAdequacy(for: item.code))
    }

    func briefingEntries(of stop: BriefingTourStop) -> [PadBriefingEntry] {
        stop.itemIds.compactMap(briefingEntry)
    }
}

// MARK: - What it is

extension BriefingSeverity {
    /// The word the briefing's own counts use.
    var word: String {
        switch self {
        case .warning: "Warning"
        case .caution: "Caution"
        case .advisory, .info: "Notice"
        }
    }
}

extension BriefingFlightPhase {
    /// Completes a sentence such as "Caution on approach".
    var place: String {
        switch self {
        case .departure: "at departure"
        case .climb: "in the climb"
        case .enroute: "en route"
        case .descent: "in the descent"
        case .approach: "on approach"
        case .destination: "at the destination"
        }
    }
}

extension PadBriefingEntry {
    var headline: String {
        switch item.category {
        case .metar, .taf: "\(noun.one) for \(item.code)"
        case .tfr: "Flight restriction"
        case .weatherAdvisory: item.title
        case .pirep: (item.severity == .warning ? "Urgent pilot report" : "Pilot report") + (airport.map { " near \($0)" } ?? "")
        case .unclassified: "Section that this app cannot read"
        case .closedUnsafeNotam, .notam: noticeHeadline
        }
    }

    private var noticeHeadline: String {
        let isClosure = item.category == .closedUnsafeNotam
        let isNearby = isDroneArea || item.notamKeyword == "OBST" || item.notamKeyword == "AIRSPACE"
        let place = airport.map { isNearby ? " near \($0)" : " at \($0)" } ?? ""
        let runway = runwayName
        let subject = runway.map { "Runway \($0)" } ?? noun.one.prefix(1).uppercased() + noun.one.dropFirst()
        if isClosure {
            return noun.one == "notice" ? "Closed or unsafe\(place)" : "\(subject)\(place), closed or unsafe"
        }
        let namesThing = runway != nil || isDroneArea || item.notamKeyword == "OBST" || noun.one == "notice"
        return namesThing ? "\(subject)\(place)" : "\(subject) notice\(place)"
    }

    private var runwayName: String? {
        // A taxiway notice can name a runway too, so only a runway notice may take the runway's name.
        guard item.notamKeyword == "RWY" else { return nil }
        let named = Set(item.encodedText.matches(of: /\bRWY (\d{1,2}[LRC]?(?:\/\d{1,2}[LRC]?)?)\b/).map { String($0.1) })
        // With several runways in the notice, one name would hide the others.
        return named.count > 1 ? nil : route?.anchor?.matchedRunwayLabel ?? named.first
    }

    /// The number under which the briefing list and the PDF carry the item.
    var reference: String? {
        switch item.category {
        case .tfr: return item.title
        case .closedUnsafeNotam, .notam:
            if item.id.hasPrefix("!") { return "NOTAM \(item.id.dropFirst())" }
            return item.title.contains(where: \.isNumber) ? "NOTAM \(item.title.replacingOccurrences(of: " · ", with: " "))" : nil
        case .metar, .taf, .pirep, .weatherAdvisory, .unclassified: return nil
        }
    }

    /// How serious the item is, and in which part of the flight.
    var seriousness: String { [item.severity.word, phase].compactMap { $0 }.joined(separator: " ") }

    var statusLine: String { [seriousness, reference].compactMap { $0 }.joined(separator: ", ") }

    /// Few characters, for choosing among the items of a group.
    var shortName: String {
        switch item.category {
        case .metar, .taf: [item.code, item.category == .taf ? noun.one : nil, item.flightCategory].compactMap { $0 }.joined(separator: " ")
        case .closedUnsafeNotam, .notam: reference.map { String($0.dropFirst("NOTAM ".count)) } ?? headline
        case .tfr, .weatherAdvisory, .pirep, .unclassified: reference ?? headline
        }
    }

    var weatherCategory: WeatherCategory? { item.flightCategory.flatMap { WeatherCategory(rawValue: $0.lowercased()) } }

    /// Without a position the route comparison has no part of the flight to offer.
    fileprivate var phase: String? {
        guard let route, route.alongTrackNm != nil || route.phase != .enroute else { return nil }
        return route.phase.place
    }

    private var isDroneArea: Bool { item.sections.contains("uoa") }

    /// The place a notice belongs to. National notices and unplaced reports carry a code instead.
    private var airport: String? {
        guard (3...4).contains(item.code.count), !["FDC", "UOA", "UUA"].contains(item.code) else { return nil }
        return item.code
    }

    /// The nouns of the briefing list's line of folded items.
    fileprivate var noun: (one: String, many: String) {
        switch item.category {
        case .metar: ("METAR", "METARs")
        case .taf: ("TAF", "TAFs")
        case .pirep: ("pilot report", "pilot reports")
        case .weatherAdvisory: ("weather advisory", "weather advisories")
        case .tfr: ("flight restriction", "flight restrictions")
        case .closedUnsafeNotam, .notam, .unclassified:
            switch item.notamKeyword {
            case _ where isDroneArea: ("drone area", "drone areas")
            case "RWY": ("runway", "runways")
            case "TWY": ("taxiway", "taxiways")
            case "APRON", "RAMP": ("apron", "aprons")
            case "OBST": ("obstacle", "obstacles")
            case "NAV": ("navaid", "navaids")
            case "COM": ("radio", "radios")
            case "SVC": ("service", "services")
            case "IAP": ("approach", "approaches")
            case "SID", "ODP": ("departure", "departures")
            case "STAR": ("arrival", "arrivals")
            case "AIRSPACE": ("airspace", "airspaces")
            default: ("notice", "notices")
            }
        }
    }
}

// MARK: - When and where the flight meets it

extension PadBriefingEntry {
    var passing: String? {
        item.passing.map { "You pass it \(PadFormat.zulu($0.earliest)) to \(PadFormat.zulu($0.latest))" }
    }

    /// When the item is in force, or how old a report is.
    @MainActor var validity: String? {
        if let effective = item.effective { return PadBriefingItemRow.words(for: effective) }
        if let observed = decoded("Observed") { return "Observed \(observed.lowercasedFirst)" }
        return decoded("Valid").map { "Valid \($0.replacingOccurrences(of: "Day", with: "day"))" }
    }

    var place: String? {
        guard let route, item.category != .unclassified else { return nil }
        guard let along = route.alongTrackNm, let across = route.crossTrackNm else {
            // A notice about the departure airport needs no position to be placed.
            return isOnMap || phase != nil ? nil : "The briefing gives no position"
        }
        var distance = across
        var touching = "on your route"
        if case let .circle(_, _, radius) = item.geometry {
            distance = max(across - radius, 0)
            touching = "across your route"
        }
        let words = if along < 1 {
            distance < 1 ? "At departure" : "\(Self.miles(distance)) from departure"
        } else {
            "\(Self.miles(along)) after departure, " + (distance < 1 ? touching : "\(Self.miles(distance)) from your route")
        }
        return isOutline ? "Center \(words.lowercasedFirst)" : words
    }

    /// Only the middle of an outline is compared with the route. Its edge can be much closer.
    fileprivate var isOutline: Bool {
        if case .polygon = item.geometry { true } else { false }
    }

    var isOnMap: Bool { item.hasLocation || route?.anchor != nil }

    var altitudeConflict: String? {
        guard route?.altitudeConflict == true else { return nil }
        let range = item.altitude
        let isKnown = range?.lowerFt != nil && (range?.upperFt != nil || range?.upperReference == .unl)
        return isKnown ? "Within 1,000 ft of your cruise altitude" : "May reach your cruise altitude"
    }

    fileprivate static func miles(_ distance: Double) -> String {
        "\(Int(distance.rounded()).formatted(.number.locale(Locale(identifier: "en_US")))) NM"
    }
}

// MARK: - What it says

extension PadBriefingEntry {
    /// Flight Service's plain wording when there is one, otherwise the decoded text.
    var text: String {
        let plain = item.plainText.trimmed
        if hasPlainWording { return plain }
        let decoded = route?.decodedText.trimmed ?? ""
        if !decoded.isEmpty { return decoded }
        return plain.isEmpty ? item.summary : plain
    }

    var hasPlainWording: Bool {
        let plain = item.plainText.trimmed
        return !plain.isEmpty && plain != item.encodedText.trimmed
    }

    /// The text as it was issued, unless that is what `text` already shows.
    var issuedText: String? {
        let issued = item.encodedText.trimmed
        return issued.isEmpty || issued == text ? nil : issued
    }

    /// The text for a few lines. A METAR is cut down to what decides the flight, a TAF gets a line per period.
    var shortText: String {
        if item.category == .taf, !hasPlainWording {
            let periods = reportValues.filter { $0.label != "Issued" }.map { "\($0.label): \($0.value)" }
            return periods.isEmpty ? text : periods.joined(separator: "\n")
        }
        guard item.category == .metar else { return text }
        let parts = [
            decoded("Wind").map { "Wind \($0.lowercasedFirst)" },
            decoded("Visibility").map { "visibility \($0)" },
            decoded("Weather").map { $0.lowercased() },
            decoded("Ceiling").map { "ceiling \($0)" },
        ].compactMap { $0 }
        return parts.isEmpty ? text : parts.joined(separator: ", ")
    }

    /// Decoded values that no other line of the entry says.
    var reportValues: [BriefingDecodedField] {
        let saidElsewhere: Set = [
            "Category", "Severity", "Location", "Flight Category", "Altitude", "Effective", "Route Crossing", "Route Position",
            "Observed", "Valid",
        ]
        return route?.decodedFields.filter { !saidElsewhere.contains($0.label) } ?? []
    }

    private func decoded(_ label: String) -> String? {
        route?.decodedFields.first { $0.label == label }?.value
    }

    /// Runways left to use, for notices about runways.
    var runwaysLeft: String? {
        guard item.category == .closedUnsafeNotam || item.notamKeyword == "RWY" else { return nil }
        return runways?.runwaysLeft
    }

    /// For the voice. Notices can run to pages, so it reads their beginning.
    @MainActor var spoken: String {
        [headline, statusLine, passing ?? validity, place, altitudeConflict, runwaysLeft, shortText.beginning(220)]
            .compactMap { $0 }.joined(separator: ". ").spokenUnits
    }
}

extension BriefingRunwayAdequacy {
    var runwaysLeft: String {
        "\(openRunwayCount) of \(openRunwayCount + closedRunwayCount) runways open" + (longestLeft.map { ", \($0)" } ?? "")
    }

    private var longestLeft: String? {
        guard openRunwayCount > 0 else { return nil }
        if let takeoff = longestTakeoffFt, takeoff == longestLandingFt { return "longest \(Self.length(takeoff))" }
        return "longest for takeoff \(Self.length(longestTakeoffFt)), for landing \(Self.length(longestLandingFt))"
    }

    static func length(_ feet: Int?) -> String {
        guard let feet else { return "not known" }
        return feet == 0 ? "none" : PadFormat.feet(Double(feet))
    }

    /// Closed runways and limits, with the contractions of the notices written out.
    static func words(_ label: String) -> String {
        let spelled = [
            ("ACFT RESTRICTION", "closed to some aircraft, read the notice"), ("LDA 0 ft", "closed for landing"),
            ("TKOF CLSD", "closed for takeoff"), ("MAX WINGSPAN", "wingspan up to"), ("CLSD", "closed"), ("RWY", "Runway"),
        ]
        return spelled.reduce(label) { $0.replacingOccurrences(of: $1.0, with: $1.1) }
    }
}

// MARK: - Several items at one stop

extension [PadBriefingEntry] {
    /// What the group consists of, as in "2 obstacles, 1 taxiway".
    var headline: String {
        let kinds = Dictionary(grouping: self, by: \.noun.one).values
            .sorted { ($1.count, $0[0].noun.one) < ($0.count, $1[0].noun.one) }
        return kinds.map { "\($0.count) \($0.count == 1 ? $0[0].noun.one : $0[0].noun.many)" }.joined(separator: ", ")
    }

    func statusLine(_ severity: BriefingSeverity) -> String {
        let phases = Set(map(\.phase))
        let shared = phases.count == 1 ? phases.first.flatMap { $0 } : nil
        return [severity.word, shared].compactMap { $0 }.joined(separator: " ")
    }

    var passing: String? {
        let windows = compactMap(\.item.passing)
        guard let first = windows.map(\.earliest).min(), let last = windows.map(\.latest).max() else { return nil }
        let which = windows.count == count ? "You pass them" : "You pass \(windows.count) of them"
        return "\(which) \(PadFormat.zulu(first)) to \(PadFormat.zulu(last))"
    }

    var place: String? {
        guard let first = filter({ !$0.isOutline }).compactMap(\.route?.alongTrackNm).min() else { return nil }
        return first < 1 ? "The first is at departure" : "The first is \(PadBriefingEntry.miles(first)) after departure"
    }

    var altitudeConflict: String? {
        let conflicts = compactMap(\.altitudeConflict)
        guard let words = Set(conflicts).count > 1 ? "may reach your cruise altitude" : conflicts.first?.lowercasedFirst else { return nil }
        return "\(conflicts.count) of \(count) \(words)"
    }

    var spoken: String {
        [headline, passing, place, altitudeConflict].compactMap { $0 }.joined(separator: ". ").spokenUnits
    }
}

extension String {
    /// Units and times as they are said on the radio.
    var spokenUnits: String {
        [(#"(\d{2}:\d{2})Z"#, "$1 Zulu"), (#"\b1 NM\b"#, "1 nautical mile"), (#"\b1 SM\b"#, "1 statute mile"),
         (#"(\d) NM\b"#, "$1 nautical miles"), (#"(\d) SM\b"#, "$1 statute miles"),
         (#"(\d) ft\b"#, "$1 feet"), (#"(\d) kt\b"#, "$1 knots")]
            .reduce(self) { $0.replacingOccurrences(of: $1.0, with: $1.1, options: .regularExpression) }
    }
}

private extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
    var lowercasedFirst: String { prefix(1).lowercased() + dropFirst() }

    /// The first characters, ending with a whole word.
    func beginning(_ length: Int) -> String {
        guard count > length else { return self }
        let start = prefix(length)
        return String(start.lastIndex(of: " ").map { start[..<$0] } ?? start)
    }
}
