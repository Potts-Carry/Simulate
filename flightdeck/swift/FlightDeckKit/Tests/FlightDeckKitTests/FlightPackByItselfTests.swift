import Foundation
import Testing
@testable import FlightDeckKit

/// When the data of a planned flight comes to the device without being asked for.
@Suite("A planned flight comes by itself")
@MainActor
struct FlightPackByItselfTests {
    private typealias Fixture = OfflineAreaTests

    private let root: URL
    private let defaultsName: String
    private let list: URL
    private let store: AeroDataPackStore
    private let east = Self.flight("east", [[40.69, -74.17], [41.07, -73.71]])
    private let west = Self.flight("west", [[33.94, -118.41], [34.43, -119.84]])

    init() throws {
        defaultsName = "FlightPackByItselfTests.\(UUID().uuidString)"
        root = FileManager.default.temporaryDirectory.appendingPathComponent(defaultsName)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        list = root.appendingPathComponent("list.json")
        let entries = [
            try Fixture.publish(.sectional, "new-york", bounds: [-77.3, 39.8, -68.8, 44.3], in: root),
            try Fixture.publish(.sectional, "los-angeles", bounds: [-121.7, 31.9, -114.9, 36.3], in: root),
        ]
        try Data("{\"entries\": [\(entries.joined(separator: ","))]}".utf8).write(to: list)
        let defaults = try #require(UserDefaults(suiteName: defaultsName))
        AeroSubscriptions(defaults: defaults).seedVersion = 5
        store = try Fixture.makeStore(root: root, defaults: defaults, list: list)
        store.subscriptions.keep(OfflineChoice(products: [.vfrCharts]))
    }

    private static func flight(_ id: String, _ places: [[Double]]) -> OfflineArea {
        OfflineArea(id: "route/\(id)", title: id, place: .route(places: places, airports: places))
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

    private var here: Set<String> { ChartSheets.installedSheetIds(set: .sectional, root: store.root(of: .sectional)) }
    private var areas: [String] { store.subscriptions.offline.areas.map(\.id) }

    @Test("It comes over a connection that costs nothing, and waits for a tap over one that is metered")
    func whichConnection() async {
        defer { cleanUp() }
        #expect(await !store.keepPackByItself(east, for: "plan"), "nothing is known about the connection yet")
        await connect(Fixture.metered)
        #expect(await !store.keepPackByItself(east, for: "plan"))
        await settle()
        #expect(areas.isEmpty && here.isEmpty)
        #expect(await store.keepPack(east, for: "plan"))
        await settle()
        #expect(here == ["new-york"])

        await connect(Fixture.free)
        #expect(await store.keepPackByItself(west, for: "another plan"))
        await settle()
        #expect(here == ["new-york", "los-angeles"])
    }

    @Test("However often the route changes, a plan has one area")
    func aChangedRoute() async {
        defer { cleanUp() }
        await connect(Fixture.free)
        for flight in [east, west, east, west] {
            #expect(await store.keepPackByItself(flight, for: "plan"))
        }
        await settle()
        #expect(areas == ["route/west"] && here == ["los-angeles"])
    }

    @Test("Without room for all of it nothing starts, and what was there stays")
    func tooLittleRoom() async throws {
        defer { cleanUp() }
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(east, for: "plan"))
        await settle()
        let bytes = try await store.bytesToFetch(for: #require(store.pack(for: west)), plan: "plan")
        store.freeRoom = { AeroDataPackStore.spareRoom + bytes - 1 }
        #expect(await !store.keepPackByItself(west, for: "plan"))
        await settle()
        #expect(areas == ["route/east"] && here == ["new-york"])
        store.freeRoom = { AeroDataPackStore.spareRoom + bytes }
        #expect(await store.keepPackByItself(west, for: "plan"))
    }

    @Test("On Wi-Fi that leads nowhere a changed route takes nothing away, by itself or with a tap")
    func aConnectionThatLeadsNowhere() async {
        defer { cleanUp() }
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(east, for: "plan"))
        await settle()
        store.listUrls = (primary: root.appendingPathComponent("nowhere.json"), fallback: nil)
        #expect(await !store.keepPackByItself(west, for: "plan"))
        #expect(await !store.keepPack(west, for: "plan"))
        await settle()
        #expect(areas == ["route/east"] && here == ["new-york"])
        store.listUrls = (primary: list, fallback: nil)
        #expect(await store.keepPack(west, for: "plan"))
    }

    @Test("A flight the pilot removed comes back only when asked for, also after the next start")
    func aRemovedFlight() async throws {
        defer { cleanUp() }
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(east, for: "plan"))
        await settle()
        store.removeArea(try #require(store.subscriptions.offline.areas.first))
        #expect(areas.isEmpty && here.isEmpty)
        #expect(await !store.keepPackByItself(west, for: "plan"), "another route is still the same flight")
        #expect(await store.keepPackByItself(west, for: "another plan"))
        let stored = AeroSubscriptions(defaults: try #require(UserDefaults(suiteName: defaultsName)))
        #expect(stored.declinedFlights == ["plan"])
        #expect(await store.keepPack(east, for: "plan"))
        #expect(await store.keepPackByItself(west, for: "plan"))
    }

    @Test("With nothing switched on, or nothing published there, no area appears")
    func nothingToKeep() async {
        defer { cleanUp() }
        await connect(Fixture.free)
        #expect(await !store.keepPackByItself(Self.flight("sea", [[10, -40], [12, -42]]), for: "plan"))
        store.subscriptions.keep(OfflineChoice())
        #expect(await !store.keepPackByItself(east, for: "plan"))
        #expect(areas.isEmpty)
    }

    @Test("Only a saved plan whose flight is still ahead counts, and never the route to try things out on")
    func whichPlan() throws {
        defer { cleanUp() }
        func controller(_ plan: StartingPlan) -> FlightDeckController {
            let folder = root.appendingPathComponent(UUID().uuidString)
            let controller = FlightDeckController(
                body: .earthWgs84Egm96, fplStoreBaseDir: folder.path, startingPlan: plan
            )
            controller.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
            return controller
        }
        #expect(controller(.example).flightPackOccasion == nil)

        let own = controller(.lastUsed)
        #expect(own.flightPackOccasion == nil, "no plan is open")
        own.setFlightPlanCodes(["KEWR", "KDOV"])
        let direct = try #require(own.flightPackOccasion)
        own.applyFormAction(.setAlternate1("KILG"))
        #expect(try #require(own.flightPackOccasion) != direct, "another alternate is looked at again")

        own.applyFormAction(
            .setLocalDeparture(dateMmddyyyy: "06/15/2041", hhmm: "1200", tzOffsetMinutes: 0, tzLabel: "UTC")
        )
        #expect(own.flightPackOccasion != nil)
        let end = try #require(own.plannedFlightArea?.untilS)
        own.dataPackStore.realClock = { Date(timeIntervalSince1970: end + 1) }
        #expect(own.flightPackOccasion == nil, "the flight is over")
    }
}
