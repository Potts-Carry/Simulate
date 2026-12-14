import Testing
@testable import FlightDeckKit

/// Item → PDF jump (design-briefing-map §5.5, step E2). Page numbers below are from the real
/// KEWR→N51 briefing measured with PDFKit (0-based indices).
@Suite("Briefing PDF target")
struct BriefingPdfTargetTests {
    private static func item(_ id: String, _ category: BriefingHazardCategory, title: String = "") -> BriefingAttentionItem {
        BriefingAttentionItem(id: id, category: category, severity: .caution, code: "EWR", title: title, summary: "")
    }

    @Test("A closed NOTAM opens its Adverse Conditions entry, another NOTAM its section")
    func notams() {
        let closed = BriefingPdfTarget.of(Self.item("!EWR 12/069", .closedUnsafeNotam))
        #expect(closed.terms == ["!EWR 12/069"] && closed.highlight)
        #expect(closed.choose(hitPages: [3, 39], contentsPages: [2]) == 0)
        let other = BriefingPdfTarget.of(Self.item("!EWR 12/069", .notam))
        #expect(other.choose(hitPages: [3, 39], contentsPages: [2]) == 1)
    }

    @Test("Weather jumps to its section heading, skipping the table of contents")
    func weather() {
        let metar = BriefingPdfTarget.of(Self.item("metar-KEWR", .metar))
        #expect(metar.terms == ["METARs"] && !metar.highlight)
        #expect(metar.choose(hitPages: [2, 14], contentsPages: [2]) == 1)
        #expect(BriefingPdfTarget.of(Self.item("wx", .weatherAdvisory, title: "G-AIRMET Icing GICING")).terms == ["G-AIRMETs"])
        #expect(metar.choose(hitPages: [2], contentsPages: [2]) == nil)
    }
}
