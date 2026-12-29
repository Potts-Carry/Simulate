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

    @Test("A flight the pilot removed comes back only when asked for, also after the next start and with a detour")
    func aRemovedFlight() async throws {
        defer { cleanUp() }
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(east, for: "plan"))
        await settle()
        store.removeArea(try #require(store.subscriptions.offline.areas.first))
        #expect(areas.isEmpty && here.isEmpty)
        #expect(try await !anotherStart().keepPackByItself(east, for: "plan"))
        let detour = Self.flight("detour", [[40.69, -74.17], [41.5, -74.1], [41.07, -73.71]])
        #expect(await !store.keepPackByItself(detour, for: "plan"), "it is still the same flight")

        #expect(await store.keepPackByItself(west, for: "plan"), "quite another flight in the same plan")
        #expect(await store.keepPackByItself(east, for: "another plan"))
        #expect(await store.keepPack(detour, for: "plan"))
        #expect(await store.keepPackByItself(east, for: "plan"))
    }

    /// The store of the next start of the app.
    private func anotherStart() async throws -> AeroDataPackStore {
        let next = try Fixture.makeStore(root: root, defaults: #require(UserDefaults(suiteName: defaultsName)), list: list)
        next.realClock = store.realClock
        await next.keepUpToDate(over: AsyncStream { stream in
            stream.yield(Fixture.free)
            stream.finish()
        })
        await next.productQueueTask?.value
        await next.sheetQueueTask?.value
        return next
    }

    @Test("Another plan that is opened without Wi-Fi ends it too, also after the next start of the app")
    func anotherPlanWithoutWiFi() async throws {
        defer { cleanUp() }
        passTime(days: 0)
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(east, for: "plan"))
        await settle()
        let next = try await anotherStart()
        next.noteNeed(of: west, for: "another plan")
        #expect(next.subscriptions.offline.areas.map(\.untilS) == [Fixture.endOfFlight.addingTimeInterval(2 * 86_400).timeIntervalSince1970])
        next.noteNeed(of: east, for: "plan")
        #expect(next.subscriptions.offline.areas.map(\.untilS) == [nil], "its plan is the open one again")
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

    /// The store's clock, `days` after the planned flight.
    private func passTime(days: Double) { store.realClock = { Fixture.endOfFlight.addingTimeInterval(days * 86_400) } }

    @Test("Without a time it stays while its plan is open, and ends two days after another plan took its place")
    func aPlanWithoutATime() async {
        defer { cleanUp() }
        passTime(days: 0)
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(east, for: "plan"))
        await settle()
        passTime(days: 9)
        await connect(Fixture.metered)
        #expect(here == ["new-york"], "days later at an airfield without Wi-Fi")

        await connect(Fixture.free)
        #expect(await store.keepPackByItself(west, for: "another plan"))
        await settle()
        #expect(here == ["new-york", "los-angeles"])
        store.noteNeed(of: east, for: "plan")
        passTime(days: 10)
        store.noteNeed(of: west, for: "another plan")
        passTime(days: 11.5)
        await connect(Fixture.metered)
        #expect(here == ["new-york", "los-angeles"], "the two days count from the last time its plan was open")
        passTime(days: 12.5)
        await connect(Fixture.metered)
        #expect(areas == ["route/west"] && here == ["los-angeles"])
    }

    @Test("A flight that is put off keeps its data also without Wi-Fi, but takes no other area away for it")
    func aFlightPutOff() async {
        defer { cleanUp() }
        func leaving(_ flight: OfflineArea, day: Double) -> OfflineArea {
            var flight = flight
            flight.untilS = Fixture.endOfFlight.addingTimeInterval((day + 2) * 86_400).timeIntervalSince1970
            return flight
        }
        passTime(days: 0)
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(leaving(east, day: 0), for: "plan"))
        await settle()
        await connect(Fixture.metered)
        store.noteNeed(of: leaving(east, day: 7), for: "plan")
        passTime(days: 5)
        await connect(Fixture.metered)
        #expect(here == ["new-york"])

        store.subscriptions.keep(OfflineChoice(products: [.vfrCharts], areas: store.subscriptions.offline.areas + [west]))
        store.noteNeed(of: west, for: "plan")
        #expect(areas == ["route/east", "route/west"], "that needs an answer of the publisher")
    }

    @Test("What the pilot asked for once does not end with the plan, also after the route changed")
    func anAskedFlight() async {
        defer { cleanUp() }
        passTime(days: 0)
        await connect(Fixture.free)
        #expect(await store.keepPackByItself(east, for: "plan"))
        #expect(await store.keepPack(east, for: "plan"))
        #expect(await store.keepPackByItself(west, for: "plan"))
        #expect(await store.keepPackByItself(east, for: "another plan"))
        #expect(store.subscriptions.offline.areas.first { $0.id == "route/west" }?.untilS == nil)
        #expect(await store.keepPackByItself(west, for: "a third plan"))
        #expect(store.subscriptions.offline.areas.first { $0.id == "route/east" }?.untilS != nil)
    }

    private func controller(_ plan: StartingPlan, store: AeroDataPackStore? = nil) -> FlightDeckController {
        let folder = root.appendingPathComponent(UUID().uuidString)
        let controller = FlightDeckController(
            body: .earthWgs84Egm96, dataPackStore: store, fplStoreBaseDir: folder.path, startingPlan: plan
        )
        controller.filingAuthGateOverride = .authenticated(userId: "test-pilot", expiresAtUnix: 2_500_000_000)
        return controller
    }

    @Test("It starts when nothing about the flight has changed for a while, sooner once the plan is closed")
    func aSettledRoute() async throws {
        defer { cleanUp() }
        await connect(Fixture.free)
        let controller = controller(.lastUsed, store: store)
        // This store has no airports to look up.
        controller.setFlightPlanCodes(["4041N07410W", "4104N07343W"])
        let open = try #require(controller.flightPackOccasion(isPlanOpen: true))
        let closed = try #require(controller.flightPackOccasion(isPlanOpen: false))
        #expect(open.settlingTime > closed.settlingTime)

        controller.setFlightPlanCodes(["4041N07410W", "4120N07343W"])
        await controller.keepFlightPackByItself(open, after: .zero)
        #expect(areas.isEmpty, "the route is another one now")
        await controller.keepFlightPackByItself(try #require(controller.flightPackOccasion(isPlanOpen: true)), after: .zero)
        #expect(areas.count == 1 && areas.first == controller.plannedFlightArea?.id)
        #expect(store.subscriptions.offline.areas.first?.untilS == nil)
    }

    @Test("Only a saved plan whose flight is still ahead counts, and never the route to try things out on")
    func whichPlan() throws {
        defer { cleanUp() }
        #expect(controller(.example).flightPackOccasion(isPlanOpen: false) == nil)

        let own = controller(.lastUsed)
        #expect(own.flightPackOccasion(isPlanOpen: false) == nil, "no plan is open")
        own.setFlightPlanCodes(["KEWR", "KDOV"])
        let direct = try #require(own.flightPackOccasion(isPlanOpen: false))
        own.applyFormAction(.setAlternate1("KILG"))
        let planned = try #require(own.flightPackOccasion(isPlanOpen: false))
        #expect(planned != direct, "another alternate is looked at again")

        own.applyFormAction(
            .setLocalDeparture(dateMmddyyyy: "06/15/2041", hhmm: "1200", tzOffsetMinutes: 0, tzLabel: "UTC")
        )
        #expect(try #require(own.flightPackOccasion(isPlanOpen: false)) != planned, "and so is another day")
        let end = try #require(own.plannedFlightArea?.untilS)
        own.dataPackStore.realClock = { Date(timeIntervalSince1970: end + 1) }
        #expect(own.flightPackOccasion(isPlanOpen: false) == nil, "the flight is over")
    }
}
