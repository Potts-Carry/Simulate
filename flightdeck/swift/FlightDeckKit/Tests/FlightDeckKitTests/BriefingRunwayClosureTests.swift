import Foundation
import Testing
@testable import FlightDeckKit

/// Whole-runway closures (design-briefing-map §5.2). Texts are the real KEWR→N51 shapes.
@Suite("Briefing runway closures")
struct BriefingRunwayClosureTests {
    private static func rwy(_ text: String, code: String = "KTEB") -> BriefingAttentionItem {
        BriefingAttentionItem(
            id: String(text.split(separator: " ").prefix(2).joined(separator: " ")),
            category: .notam, severity: .advisory, code: code, title: "", summary: "",
            encodedText: text, notamKeyword: "RWY"
        )
    }

    @Test("Whole, partial and daily closures parse; crossing-only does not")
    func parse() {
        let whole = BriefingRunwayClosure.parse(Self.rwy("!TEB 12/054 KTEB RWY 06/24 CLSD 202612161100-202612161700"))
        #expect(whole?.endA == "06" && whole?.endB == "24" && whole?.airport == "KTEB" && whole?.extent == .whole)
        let partial = BriefingRunwayClosure.parse(Self.rwy("!SMQ 03/006 KSMQ RWY 17/35 N 650FT CLSD 202503301841-PERM"))
        #expect(partial?.extent == .partial(side: "N", lengthFt: 650))
        let daily = BriefingRunwayClosure.parse(Self.rwy("!MIV 12/119 N40 RWY 07/25 CLSD DLY 1200-2000 202612151200-202612182000"))
        #expect(daily?.extent == .daily(startMinute: 720, endMinute: 1200))
        let both = BriefingRunwayClosure.parse(Self.rwy("!TEB 12/060 KTEB RWY 06/24 SW 1500FT CLSD DLY 0300-0900 2612150300-2612200900"))
        #expect(both?.extent == .partialDaily(side: "SW", lengthFt: 1500, startMinute: 180, endMinute: 540))
        #expect(BriefingRunwayClosure.parse(Self.rwy("!MIV 12/097 N40 RWY 07/25 CLSD TO XNG 202612110023-202703311800")) == nil)

        // Trailing EST, spaced FT, plainText fallback, and ddntm closedUnsafeNotam with nil notamKeyword
        let trailingEst = BriefingRunwayClosure.parse(Self.rwy("!SMQ 03/006 KSMQ RWY 17/35 N 650 FT CLSD 202503301841-PERM EST"))
        #expect(trailingEst?.extent == .partial(side: "N", lengthFt: 650))

        let plainOnly = BriefingAttentionItem(
            id: "!SMQ 03/006",
            category: .closedUnsafeNotam,
            severity: .warning,
            code: "SMQ",
            title: "SMQ 03/006",
            summary: "Runway 17/35 N 650 feet closed",
            encodedText: "",
            plainText: "Runway 17/35 N 650 feet closed Mar 30, 2025 1841Z-permanent",
            notamKeyword: nil
        )
        #expect(BriefingRunwayClosure.parse(plainOnly)?.extent == .partial(side: "N", lengthFt: 650))
    }

    @Test("A partial closure covers only its side; a daily one is closed only in its hours")
    func extents() throws {
        // 17/35 runs north-south: end 35 (A) is the north end here.
        let seg = SurveyedRunwaySegment(endA: "35", lonA: -74.6, latA: 40.63, endB: "17", lonB: -74.6, latB: 40.61, lengthM: 2224, widthM: 23)
        let partial = try #require(BriefingRunwayClosure.parse(Self.rwy("!SMQ 03/006 KSMQ RWY 17/35 N 650FT CLSD 202503301841-PERM")))
        let line = try #require(partial.line(on: seg, departure: Date()))
        #expect(line.latA == 40.63 && !line.markEnds)
        #expect(abs((line.latA - line.latB) - 0.02 * (650 * 0.3048 / 2224)) < 1e-6)
        let daily = try #require(BriefingRunwayClosure.parse(Self.rwy("!MIV 12/119 N40 RWY 07/25 CLSD DLY 1200-2000 202612151200-202612182000")))
        let noon = Date(timeIntervalSince1970: Double(1_797_000_000 - 1_797_000_000 % 86_400 + 13 * 3_600))
        let night = noon.addingTimeInterval(10 * 3_600)
        #expect(daily.isClosed(at: noon) && !daily.isClosed(at: night))
        #expect(daily.line(on: seg, departure: night)?.scheduled == true)
        #expect(daily.line(on: seg, departure: noon)?.markEnds == true)
    }

    @Test("Runway ends match with or without a leading zero, in either order")
    func matchSegment() {
        let closure = BriefingRunwayClosure(itemId: "x", airport: "KTEB", endA: "06", endB: "24", extent: .whole)
        let seg = SurveyedRunwaySegment(endA: "24", lonA: 1, latA: 2, endB: "6", lonB: 3, latB: 4, lengthM: 2000, widthM: 45)
        #expect(closure.segment(in: [seg]) == seg)
        #expect(!BriefingRunwayClosure.sameEnd("6L", "6R"))
    }

    @Test("A placed closure becomes a red line with an X at each end")
    func geoJson() {
        let item = Self.rwy("!TEB 12/054 KTEB RWY 06/24 CLSD 202612161100-202612161700")
        let json = BriefingGeoJsonBuilder.buildGeoJson(
            items: [item], visibleGroups: Set(BriefingFilterGroup.allCases),
            runwayClosures: [BriefingRunwayClosureLine(itemId: item.id, lonA: -74.06, latA: 40.85, lonB: -74.05, latB: 40.86)]
        )
        #expect(json.contains("\"runway_closed\""))
        #expect(json.components(separatedBy: "\"runway_closed_end\"").count == 4)
    }

    @Test("The closure line carries its NOTAM's severity, and its ends follow selection")
    func severityAndSelection() throws {
        let base = Self.rwy("!TEB 12/054 KTEB RWY 06/24 CLSD 202612161100-202612161700")
        let item = BriefingAttentionItem(
            id: base.id, category: base.category, severity: .advisory, code: base.code, title: base.title,
            summary: base.summary, encodedText: base.encodedText, notamKeyword: base.notamKeyword
        )
        let json = BriefingGeoJsonBuilder.buildGeoJson(
            items: [item], visibleGroups: Set(BriefingFilterGroup.allCases), selectedItemId: item.id,
            runwayClosures: [BriefingRunwayClosureLine(itemId: item.id, lonA: -74.06, latA: 40.85, lonB: -74.05, latB: 40.86)]
        )
        let obj = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any]
        let props = (obj?["features"] as? [[String: Any]] ?? []).compactMap { $0["properties"] as? [String: Any] }
        let line = props.first { $0["kind"] as? String == "runway_closed" }
        #expect(line?["severity"] as? String == "advisory")
        let ends = props.filter { $0["kind"] as? String == "runway_closed_end" }
        #expect(ends.count == 3 && ends.allSatisfy { $0["selected"] as? Bool == true })
    }
}
