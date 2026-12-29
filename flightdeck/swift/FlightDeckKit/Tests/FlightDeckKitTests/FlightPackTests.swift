import Foundation
import Testing
@testable import FlightDeckKit

/// The data of a planned flight: what it lacks, and what becomes of it when the route changes.
@Suite("Pack of a planned flight")
@MainActor
struct FlightPackTests {
    private typealias Fixture = OfflineAreaTests

    private static let newark = [40.69, -74.17]
    private static let whitePlains = [41.07, -73.71]
    private static let losAngeles = [33.94, -118.41]
    private static let santaBarbara = [34.43, -119.84]

    private let root: URL
    private let defaultsName: String
    private let list: URL
    private let store: AeroDataPackStore

    init() throws {
        defaultsName = "FlightPackTests.\(UUID().uuidString)"
        root = FileManager.default.temporaryDirectory.appendingPathComponent(defaultsName)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        list = root.appendingPathComponent("list.json")
        let entries = [
            try Fixture.publish(.sectional, "new-york", bounds: [-77.3, 39.8, -68.8, 44.3], in: root),
            try Fixture.publish(.sectional, "los-angeles", bounds: [-121.7, 31.9, -114.9, 36.3], in: root),
            try Fixture.publish(.dtppVolumes, "ne-2", bounds: [-79.8, 38.9, -71.8, 45.1], states: ["NJ", "NY"], in: root),
        ]
        try Data("{\"entries\": [\(entries.joined(separator: ","))]}".utf8).write(to: list)
        let defaults = try #require(UserDefaults(suiteName: defaultsName))
        AeroSubscriptions(defaults: defaults).seedVersion = 5
        store = try Fixture.makeStore(root: root, defaults: defaults, list: list)
        store.subscriptions.keep(OfflineChoice(products: [.vfrCharts, .ifrCharts, .plates]))
    }

    private func cleanUp() {
        try? FileManager.default.removeItem(at: root)
        UserDefaults().removePersistentDomain(forName: defaultsName)
    }

    private func connect(_ connection: AeroNetwork) async {
        await store.keepUpToDate(over: AsyncStream { stream in
            stream.yield(connection)
            stream.finish()
        })
        await settle()
    }

    private func settle() async {
        await store.productQueueTask?.value
        await store.sheetQueueTask?.value
    }

    private var here: Set<String> {
        ChartSet.all.reduce(into: []) { all, set in
            all.formUnion(ChartSheets.installedSheetIds(set: set, root: store.root(of: set)).map { set.keyPrefix + $0 })
        }
    }

    private func flight(_ id: String, _ places: [[Double]], alternates: [[Double]] = [], until: Date? = nil) -> OfflineArea {
        OfflineArea(id: "route/\(id)", title: id, place: .route(places: places, airports: places + alternates), until: until)
    }

    private var east: OfflineArea { flight("east", [Self.newark, Self.whitePlains]) }
    private var west: OfflineArea { flight("west", [Self.losAngeles, Self.santaBarbara]) }

    private var areas: [OfflineArea] { store.subscriptions.offline.areas }

    @Test("It names what is not here, and what nobody publishes, also before the flight is kept")
    func whatIsMissing() async throws {
        defer { cleanUp() }
        #expect(store.pack(for: east) == nil, "without the lists nobody can say")
        await connect(Fixture.metered)
        let before = try #require(store.pack(for: east))
        #expect(before.parts.map(\.product) == [.vfrCharts, .ifrCharts, .plates])
        #expect(before.parts[1].files == .unpublished)
        guard case .missing(let charts, let chartBytes) = before.parts[0].files,
              case .missing(let plates, let plateBytes) = before.parts[2].files else {
            Issue.record("both have to be missing: \(before.parts)")
            return
        }
        #expect(charts == ["new-york"] && plates == ["ne-2"])
        #expect(try await store.bytesToFetch(for: before, plan: "plan") == chartBytes + plateBytes)
        #expect(!before.isComplete && areas.isEmpty)

        await store.keepPack(east, for: "plan")
        await settle()
        let after = try #require(store.pack(for: east))
        #expect(after.parts.map(\.files) == [.here, .unpublished, .here])
        #expect(try await store.bytesToFetch(for: after, plan: "plan") == 0)
    }

    @Test("Another alternate is looked at again, although the route is the same")
    func anotherAlternate() async throws {
        defer { cleanUp() }
        await connect(Fixture.free)
        await store.keepPack(east, for: "plan")
        await settle()
        let planned = flight("east", [Self.newark, Self.whitePlains], alternates: [Self.losAngeles])
        #expect(try #require(store.pack(for: planned)).parts[0].files.names == ["los-angeles"])
        await store.keepPack(planned, for: "plan")
        await settle()
        #expect(here == ["new-york", "los-angeles", "dtpp/ne-2"] && areas.map(\.place) == [planned.place])
    }

    @Test("The area of a changed route takes the place of the one before, and leaves other plans alone")
    func aChangedRoute() async {
        defer { cleanUp() }
        await connect(Fixture.free)
        await store.keepPack(east, for: "plan")
        await store.keepPack(flight("other", [Self.newark, Self.whitePlains]), for: "another plan")
        await store.keepPack(west, for: "plan")
        await settle()
        #expect(areas.map(\.id) == ["route/west", "route/other"], "at the same place in the list")
        #expect(here == ["los-angeles", "new-york", "dtpp/ne-2"])
        await store.keepPack(west, for: "another plan")
        await settle()
        #expect(areas.map(\.id) == ["route/west"] && here == ["los-angeles"])
    }

    @Test("Without a connection a changed route takes nothing away")
    func aRouteChangedInTheAir() async {
        defer { cleanUp() }
        await connect(Fixture.free)
        await store.keepPack(east, for: "plan")
        await settle()
        await connect(AeroNetwork(isReachable: false, isMetered: false))
        #expect(store.isOffline)
        await store.keepPack(west, for: "plan")
        await settle()
        #expect(areas.map(\.id) == ["route/east"] && here == ["new-york", "dtpp/ne-2"])
        await connect(Fixture.metered)
        await store.keepPack(west, for: "plan")
        await settle()
        #expect(areas.map(\.id) == ["route/west"] && here == ["los-angeles"])
    }

    @Test("An area the pilot added stays the pilot's own")
    func anAreaAddedByHand() async {
        defer { cleanUp() }
        await connect(Fixture.free)
        store.keep(OfflineChoice(products: [.vfrCharts], areas: [east]), isAsked: true)
        await store.keepPack(flight("east", [Self.newark, Self.whitePlains], until: Fixture.endOfFlight), for: "plan")
        #expect(areas == [east], "it still stays until it is removed")
        await store.keepPack(west, for: "plan")
        await settle()
        #expect(areas.map(\.id) == ["route/east", "route/west"] && here == ["new-york", "los-angeles"])
    }

    @Test("Over a metered connection a tap brings this flight and nothing else")
    func onlyThisFlight() async {
        defer { cleanUp() }
        await connect(Fixture.metered)
        store.keep(OfflineChoice(products: [.vfrCharts], areas: [east]), isAsked: false)
        await store.keepPack(west, for: "plan")
        await settle()
        #expect(here == ["los-angeles"] && store.status(of: east).state == .missing)
    }

    @Test("One product can be fetched alone, and says how far it is")
    func oneProduct() async {
        defer { cleanUp() }
        await connect(Fixture.metered)
        await store.keepPack(east, for: "plan", only: .plates)
        #expect(store.progress(of: .vfrCharts, for: east) == nil)
        guard case .running(done: 0, _) = store.progress(of: .plates, for: east) else {
            Issue.record("plates have to be on their way")
            return
        }
        await settle()
        #expect(here == ["dtpp/ne-2"] && store.progress(of: .plates, for: east) == nil)
        await store.keepPack(east, for: "plan", only: .vfrCharts)
        store.stopFetching(for: east, only: .vfrCharts)
        #expect(!store.activity.isBusy)
        await settle()
        #expect(here == ["dtpp/ne-2"])
    }

    @Test("Winds that move the arrival change nothing, another day does")
    func theEndOfAFlight() throws {
        defer { cleanUp() }
        func leaving(_ seconds: Double) -> OfflineArea {
            flight("east", [Self.newark, Self.whitePlains], until: Fixture.endOfFlight.addingTimeInterval(seconds))
        }
        let kept = OfflineChoice().packing(leaving(0), for: "plan")
        #expect(kept.packing(leaving(3_600), for: "plan") == kept)
        #expect(kept.packing(leaving(7 * 86_400), for: "plan").areas.map(\.untilS) == [leaving(7 * 86_400).untilS])
        #expect(kept.packing(east, for: "plan").areas.map(\.untilS) == [nil], "without a time it stays")

        let stored = Data(#"{"products":["plates"],"areas":[{"id":"a","title":"A","place":{"kind":"named","area":"us-nj"}}]}"#.utf8)
        #expect(try JSONDecoder().decode(OfflineChoice.self, from: stored).areas.map(\.planId) == [nil])
    }
}

private extension FlightPack.Files {
    var names: [String] { if case .missing(let names, _) = self { names } else { [] } }
}
