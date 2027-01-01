import FlightDeckKit
import Testing

@Suite("Chart and terrain files on the map")
struct MapSheetsTests {
    private let map = MapSheets(
        drapedUrl: "chartpack://seattle", flatPaths: [], terrainRevision: 1, terrainMaxZoom: 12
    )

    private func changed(_ change: (inout MapSheets) -> Void) -> MapSheets {
        var next = map
        change(&next)
        return next
    }

    @Test("A sheet that comes or goes takes its place on the map that stands")
    func nextSheet() {
        let next = changed { $0.drapedUrl = "chartpack://seattle+portland" }
        #expect(map.change(to: next) == .charts(drapedUrl: "chartpack://seattle+portland", flatPaths: nil))
        #expect(next.change(to: map) == .charts(drapedUrl: "chartpack://seattle", flatPaths: nil))

        let flat = changed { $0.drapedUrl = nil; $0.flatPaths = ["seattle"] }
        var more = flat
        more.flatPaths = ["portland", "seattle"]
        #expect(flat.change(to: more) == .charts(drapedUrl: nil, flatPaths: ["portland", "seattle"]))
    }

    @Test("Terrain files change nothing on a map that has terrain as detailed from elsewhere")
    func terrain() {
        let next = changed { $0.terrainRevision = 2 }
        #expect(map.change(to: next) == .charts(drapedUrl: nil, flatPaths: nil))
        let coarser = changed { $0.terrainRevision = 2; $0.terrainMaxZoom = 8 }
        #expect(map.change(to: coarser) == .charts(drapedUrl: nil, flatPaths: nil))
        #expect(map.replaced(by: coarser).terrainMaxZoom == 12, "the map still asks for its own detail")
    }

    @Test("A map made without a network is made anew for the first terrain that is more detailed")
    func terrainOffline() {
        let offline = changed { $0.terrainMaxZoom = 8 }
        #expect(offline.change(to: changed { $0.terrainRevision = 2; $0.terrainMaxZoom = 11 }) == .style)
        let online = changed { $0.terrainMaxZoom = 12 }
        #expect(
            offline.change(to: online) == .charts(drapedUrl: nil, flatPaths: nil),
            "a network that comes back does not take the map away under the pilot"
        )
    }

    @Test("The first sheet and the last one change what is under the paper, and so the style")
    func paper() {
        let bare = changed { $0.drapedUrl = nil }
        #expect(bare.change(to: map) == .style)
        #expect(map.change(to: bare) == .style)
        #expect(map.change(to: changed { $0.drapedUrl = nil; $0.flatPaths = ["seattle"] }) == .style)
    }

    @Test("Files for a chart that is not shown leave the map alone")
    func hidden() {
        let bare = changed { $0.drapedUrl = nil }
        #expect(bare.change(to: bare) == .charts(drapedUrl: nil, flatPaths: nil))
    }
}
