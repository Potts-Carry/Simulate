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

    @Test("Whole-runway closures parse; partial, scheduled and crossing-only do not")
    func parse() {
        let whole = BriefingRunwayClosure.parse(Self.rwy("!TEB 12/054 KTEB RWY 06/24 CLSD 202612161100-202612161700"))
        #expect(whole?.endA == "06" && whole?.endB == "24" && whole?.airport == "KTEB")
        #expect(BriefingRunwayClosure.parse(Self.rwy("!SMQ 03/006 KSMQ RWY 17/35 N 650FT CLSD 202503301841-PERM")) == nil)
        #expect(BriefingRunwayClosure.parse(Self.rwy("!MIV 12/119 N40 RWY 07/25 CLSD DLY 1200-2000 202612151200-202612182000")) == nil)
        #expect(BriefingRunwayClosure.parse(Self.rwy("!MIV 12/097 N40 RWY 07/25 CLSD TO XNG 202612110023-202703311800")) == nil)
    }

    @Test("Runway ends match with or without a leading zero, in either order")
    func matchSegment() {
        let closure = BriefingRunwayClosure(itemId: "x", airport: "KTEB", endA: "06", endB: "24")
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
        #expect(json.components(separatedBy: "\"runway_closed_end\"").count == 3)
    }
}
