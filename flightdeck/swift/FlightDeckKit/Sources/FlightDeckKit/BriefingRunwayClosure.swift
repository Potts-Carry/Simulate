import Foundation

/// A runway closure parsed from a RWY NOTAM (design-briefing-map §5.2). Three shapes are drawn:
/// - whole runway: `RWY 06/24 CLSD <time>`,
/// - partial: `RWY 17/35 N 650FT CLSD <time>` (the closed part from that side of the runway),
/// - daily: `RWY 07/25 CLSD DLY 1200-2000 <time>` (closed during those UTC hours each day),
///   also combined with a partial closure.
/// Anything else (`CLSD TO XNG`, conditions, multiple runways) is not drawn; it stays in the
/// panel with its text.
public struct BriefingRunwayClosure: Equatable, Sendable {
    public enum Extent: Equatable, Sendable {
        case whole
        /// The closed length from the runway end on `side` (`N`, `SW`, …).
        case partial(side: String, lengthFt: Int)
        /// Closed every day between these UTC minutes of the day (end may wrap past midnight).
        case daily(startMinute: Int, endMinute: Int)
        /// A partial closure that applies only during a daily window (`N 650FT CLSD DLY 1200-2000`).
        case partialDaily(side: String, lengthFt: Int, startMinute: Int, endMinute: Int)
    }

    public let itemId: String
    public let airport: String
    public let endA: String
    public let endB: String
    public let extent: Extent

    private static let pattern = try? NSRegularExpression(
        pattern: #"\b(?:RWY|RUNWAY)\s+(\d{1,2}[LRC]?)/(\d{1,2}[LRC]?)\s+(?:(N|S|E|W|NE|NW|SE|SW)\s+(\d{2,5})\s*(?:FT|FEET)\s+)?(?:CLSD|CLOSED)(?:\s+DLY\s+(\d{4})-(\d{4}))?"#,
        options: [.caseInsensitive]
    )

    public static func parse(_ item: BriefingAttentionItem) -> BriefingRunwayClosure? {
        guard item.notamKeyword == "RWY" || item.category == .closedUnsafeNotam,
              let pattern else {
            return nil
        }
        return parseText(item.encodedText, item: item, pattern: pattern)
            ?? parseText(item.plainText, item: item, pattern: pattern)
    }

    private static func parseText(
        _ rawText: String,
        item: BriefingAttentionItem,
        pattern: NSRegularExpression
    ) -> BriefingRunwayClosure? {
        let text = rawText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return nil }
        let upper = text.uppercased()
        if upper.contains("CLSD TO XNG") || upper.contains("CLOSED TO XNG")
            || upper.contains("CLSD TO TAXI") || upper.contains("CLOSED TO TAXI")
            || upper.contains("CLSD TO TKOF") || upper.contains("CLSD TO LDG") {
            return nil
        }
        guard let m = pattern.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)) else {
            return nil
        }
        func group(_ i: Int) -> String? {
            Range(m.range(at: i), in: text).map { String(text[$0]).uppercased() }
        }
        guard let a = group(1), let b = group(2) else { return nil }
        let extent: Extent
        let window = group(5).flatMap(minuteOfDay).flatMap { s in
            group(6).flatMap(minuteOfDay).map { (s, $0) }
        }
        if let side = group(3), let len = group(4).flatMap(Int.init) {
            if group(5) != nil {
                guard let (s, e) = window else { return nil }
                extent = .partialDaily(side: side, lengthFt: len, startMinute: s, endMinute: e)
            } else {
                extent = .partial(side: side, lengthFt: len)
            }
        } else if let s = group(5).flatMap(minuteOfDay), let e = group(6).flatMap(minuteOfDay) {
            extent = .daily(startMinute: s, endMinute: e)
        } else {
            extent = .whole
        }
        return BriefingRunwayClosure(itemId: item.id, airport: item.code, endA: a, endB: b, extent: extent)
    }

    private static func minuteOfDay(_ hhmm: String) -> Int? {
        guard hhmm.count == 4, let h = Int(hhmm.prefix(2)), let m = Int(hhmm.suffix(2)), h < 24, m < 60 else { return nil }
        return h * 60 + m
    }

    /// For a daily closure: is the runway closed at `date` (UTC time of day)?
    public func isClosed(at date: Date) -> Bool {
        let s: Int, e: Int
        switch extent {
        case let .daily(start, end), let .partialDaily(_, _, start, end): (s, e) = (start, end)
        case .whole, .partial: return true
        }
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(identifier: "UTC")!
        let c = cal.dateComponents([.hour, .minute], from: date)
        let now = (c.hour ?? 0) * 60 + (c.minute ?? 0)
        return s <= e ? (now >= s && now < e) : (now >= s || now < e)
    }

    /// `06` and `6`, `24L` and `24L` are the same runway end.
    static func sameEnd(_ x: String, _ y: String) -> Bool {
        func norm(_ s: String) -> String {
            let digits = s.prefix { $0.isNumber }
            return String(Int(digits) ?? -1) + s.dropFirst(digits.count).uppercased()
        }
        return norm(x) == norm(y)
    }

    /// The surveyed runway this closure names, ends in either order.
    public func segment(in runways: [SurveyedRunwaySegment]) -> SurveyedRunwaySegment? {
        runways.first {
            (Self.sameEnd($0.endA, endA) && Self.sameEnd($0.endB, endB))
                || (Self.sameEnd($0.endA, endB) && Self.sameEnd($0.endB, endA))
        }
    }

    /// Where to draw it on `seg` at `departure`, or nil when nothing should be drawn.
    public func line(on seg: SurveyedRunwaySegment, departure: Date) -> BriefingRunwayClosureLine? {
        switch extent {
        case .whole:
            return BriefingRunwayClosureLine(itemId: itemId, lonA: seg.lonA, latA: seg.latA, lonB: seg.lonB, latB: seg.latB)
        case .daily:
            let closed = isClosed(at: departure)
            return BriefingRunwayClosureLine(
                itemId: itemId, lonA: seg.lonA, latA: seg.latA, lonB: seg.lonB, latB: seg.latB,
                markEnds: closed, scheduled: !closed
            )
        case let .partialDaily(side, lengthFt, _, _):
            guard let part = Self(itemId: itemId, airport: airport, endA: endA, endB: endB,
                                  extent: .partial(side: side, lengthFt: lengthFt)).line(on: seg, departure: departure)
            else { return nil }
            let closed = isClosed(at: departure)
            return BriefingRunwayClosureLine(
                itemId: itemId, lonA: part.lonA, latA: part.latA, lonB: part.lonB, latB: part.latB,
                markEnds: false, scheduled: !closed
            )
        case let .partial(side, lengthFt):
            // Unit vector of the side in (east, north); pick the end lying furthest that way.
            let dir: (Double, Double) = switch side {
            case "N": (0, 1)
            case "S": (0, -1)
            case "E": (1, 0)
            case "W": (-1, 0)
            case "NE": (0.7071, 0.7071)
            case "NW": (-0.7071, 0.7071)
            case "SE": (0.7071, -0.7071)
            default: (-0.7071, -0.7071)
            }
            let cosLat = cos((seg.latA + seg.latB) / 2 * .pi / 180)
            let ax = seg.lonA * cosLat, bx = seg.lonB * cosLat
            let aScore = ax * dir.0 + seg.latA * dir.1
            let bScore = bx * dir.0 + seg.latB * dir.1
            let (from, to) = aScore >= bScore
                ? ((seg.lonA, seg.latA), (seg.lonB, seg.latB))
                : ((seg.lonB, seg.latB), (seg.lonA, seg.latA))
            let frac = min(max(Double(lengthFt) * 0.3048 / max(seg.lengthM, 1), 0), 1)
            let endLon = from.0 + (to.0 - from.0) * frac
            let endLat = from.1 + (to.1 - from.1) * frac
            return BriefingRunwayClosureLine(
                itemId: itemId, lonA: from.0, latA: from.1, lonB: endLon, latB: endLat, markEnds: false
            )
        }
    }
}

/// A closure placed on the map.
public struct BriefingRunwayClosureLine: Codable, Equatable, Sendable {
    public let itemId: String
    public let lonA: Double
    public let latA: Double
    public let lonB: Double
    public let latB: Double
    /// X marks on both ends (the whole runway is closed now).
    public let markEnds: Bool
    /// Closed at other hours, open at the planned departure: amber dashed, no X.
    public let scheduled: Bool

    public init(
        itemId: String, lonA: Double, latA: Double, lonB: Double, latB: Double,
        markEnds: Bool = true, scheduled: Bool = false
    ) {
        self.itemId = itemId
        self.lonA = lonA
        self.latA = latA
        self.lonB = lonB
        self.latB = latB
        self.markEnds = markEnds
        self.scheduled = scheduled
    }
}
