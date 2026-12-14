import Foundation

/// A whole-runway closure parsed from a RWY NOTAM (design-briefing-map §5.2, MVP): only
/// `RWY 06/24 CLSD` followed by nothing but the effective-time token. Partial closures
/// (`RWY 17/35 N 650FT CLSD`), scheduled ones (`CLSD DLY 1200-2000`) and `CLSD TO XNG` are not
/// drawn; they stay in the panel with their text.
public struct BriefingRunwayClosure: Equatable, Sendable {
    public let itemId: String
    public let airport: String
    public let endA: String
    public let endB: String

    private static let pattern = try? NSRegularExpression(
        pattern: #"\bRWY (\d{1,2}[LRC]?)/(\d{1,2}[LRC]?) CLSD(?: (\d{10}\S*))?\s*$"#
    )

    public static func parse(_ item: BriefingAttentionItem) -> BriefingRunwayClosure? {
        guard item.notamKeyword == "RWY", let pattern else { return nil }
        let text = item.encodedText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let m = pattern.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)),
              let a = Range(m.range(at: 1), in: text), let b = Range(m.range(at: 2), in: text) else { return nil }
        return BriefingRunwayClosure(itemId: item.id, airport: item.code, endA: String(text[a]), endB: String(text[b]))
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
}

/// A closure placed on the map: the runway's two ends.
public struct BriefingRunwayClosureLine: Equatable, Sendable {
    public let itemId: String
    public let lonA: Double
    public let latA: Double
    public let lonB: Double
    public let latB: Double

    public init(itemId: String, lonA: Double, latA: Double, lonB: Double, latB: Double) {
        self.itemId = itemId
        self.lonA = lonA
        self.latA = latA
        self.lonB = lonB
        self.latB = latB
    }
}
