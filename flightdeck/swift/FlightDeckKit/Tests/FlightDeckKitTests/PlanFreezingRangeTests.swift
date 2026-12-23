import Testing
@testable import FlightDeckKit

@Suite("Freezing level along the route")
struct PlanFreezingRangeTests {
    private func range(_ heightsFt: [Double]) -> PlanProfile.FreezingRange? {
        PlanProfile(
            topFt: 10_000, track: [], air: [],
            freezingLevel: heightsFt.enumerated().map { .init(distanceNm: Double($0.offset), altitudeFt: $0.element) },
            leastClearance: nil, airspaceCharted: false, airspaces: [], hazards: []
        ).freezingRange
    }

    @Test("One height for the route is the lowest, where ice can begin")
    func aNarrowRangeKeepsItsLowestHeight() throws {
        let range = try #require(range([9_310, 9_180, 9_240]))
        #expect(range.isNarrow)
        #expect(range.lowFt == 9_200)
        #expect(range.highFt == 9_300)
    }

    @Test("Heights far apart are both kept")
    func aWideRangeKeepsBothHeights() throws {
        let range = try #require(range([20, 4_960]))
        #expect(!range.isNarrow)
        #expect(range.lowFt == 0)
        #expect(range.highFt == 5_000)
    }

    @Test("A forecast without a freezing level gives no height")
    func nothingIsInvented() {
        #expect(range([]) == nil)
    }
}
