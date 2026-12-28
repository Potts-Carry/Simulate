@testable import FlightDeckKit
import Testing

@Suite("Tab and Return in the route field")
struct RouteFieldEntryTests {
    private func point(_ ident: String) -> NavigationPoint {
        NavigationPoint(
            key: "fix:\(ident)", identifier: ident, kind: .fix, name: ident, region: "K6",
            latitudeDeg: 40, longitudeDeg: -74, elevationDatumM: 0
        )
    }

    private func entry(
        _ text: String, finding idents: [String] = [], highlighted: Int = 0, isChosen: Bool = false
    ) -> RouteFieldEntry? {
        RouteFieldEntry(
            finishing: text, matches: idents.map(point), highlighted: highlighted, isChosen: isChosen, isEarth: true,
            isAirway: { $0 == "V16" }
        )
    }

    @Test("The start of a name takes the point at once", arguments: ["SB", "SBJ", "KEWR SB", "SB@4000"])
    func startOfAName(_ text: String) {
        #expect(entry(text, finding: ["SBJ", "SBY"]) == .take(point("SBJ")))
    }

    @Test("The marked match is the one that is taken")
    func markedMatch() {
        #expect(entry("SB", finding: ["SBJ", "SBY"], highlighted: 1, isChosen: true) == .take(point("SBY")))
    }

    @Test("An airway or a coordinate is not taken for a point whose name starts like it")
    func wordsThatStandForThemselves() {
        #expect(entry("SBJ V16", finding: ["V16AA"]) == .read(["SBJ", "V16"]))
        #expect(entry("3851N07702W", finding: ["38N"]) == .read(["3851N07702W"]))
        #expect(entry("V16", finding: ["V16AA"], isChosen: true) == .take(point("V16AA")))
    }

    @Test("Without a match the words are read as they are typed, and an empty field gives nothing")
    func nothingFound() {
        #expect(entry("KEWR QQQQQ") == .read(["KEWR", "QQQQQ"]))
        #expect(entry("") == nil)
        #expect(entry("  ") == nil)
    }
}
