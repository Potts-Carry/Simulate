import CryptoKit
import Foundation
import Testing
@testable import FlightDeckKit

/// Products kept for areas: what comes, what goes, and what must never go.
@Suite("Keeping products for areas")
@MainActor
struct OfflineAreaTests {
    static let endOfFlight = Date(timeIntervalSince1970: 2_241_000_000) // 2041-01-05
    static let free = AeroNetwork(isReachable: true, isMetered: false)
    static let metered = AeroNetwork(isReachable: true, isMetered: true)

    private let root: URL
    private let defaultsName: String
    private let defaults: UserDefaults
    private let list: URL
    private let store: AeroDataPackStore

    init() throws {
        defaultsName = "OfflineAreaTests.\(UUID().uuidString)"
        root = FileManager.default.temporaryDirectory.appendingPathComponent(defaultsName)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        list = root.appendingPathComponent("list.json")
        let entries = [
            try Self.publish(.sectional, "new-york", bounds: [-77.3, 39.8, -68.8, 44.3], in: root),
            try Self.publish(.sectional, "los-angeles", bounds: [-121.7, 31.9, -114.9, 36.3], in: root),
            try Self.publish(.dtppVolumes, "ne-2", bounds: [-79.8, 38.9, -71.8, 45.1], states: ["NJ", "NY"], in: root),
            try Self.publish(.terrainRegions, "east", bounds: [-90, 30, -60, 50], in: root),
        ]
        try Data("{\"entries\": [\(entries.joined(separator: ","))]}".utf8).write(to: list)
        defaults = try #require(UserDefaults(suiteName: defaultsName))
        let subscriptions = AeroSubscriptions(defaults: defaults)
        subscriptions.seedVersion = 5
        store = try Self.makeStore(root: root, defaults: defaults, list: list)
    }

    static func makeStore(root: URL, defaults: UserDefaults, list: URL) throws -> AeroDataPackStore {
        let store = AeroDataPackStore(
            storeDirectory: root.appendingPathComponent("store"), subscriptionDefaults: defaults,
            referenceUtcOverride: AiracCycleGrid.parseIso8601Utc("2041-01-10T12:00:00Z")
        )
        store.publicIpfsGatewayBaseUrls = []
        store.listUrls = (primary: list, fallback: nil)
        store.realClock = { endOfFlight.addingTimeInterval(-3600) }
        return store
    }

    /// Writes a member's file and returns its entry for the list.
    static func publish(
        _ set: ChartSet, _ id: String, bounds: [Double], states: [String] = [], in folder: URL
    ) throws -> String {
        let file = folder.appendingPathComponent("\(set.filePrefix)\(id).\(set.fileExtension)")
        let bytes = set.magic + Data(id.utf8)
        try bytes.write(to: file)
        let sha = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
        return """
        {"authority": "\(set.manifestAuthority)", "airac_code": "4101",
         "effective_date": "2041-01-03", "expires_date": "2041-01-31",
         "effective_from_utc": "2041-01-03T09:01:00Z", "effective_until_utc": "2041-01-31T09:01:00Z",
         "file": "\(file.lastPathComponent)", "url": "\(file.absoluteString)", "title": "\(id)",
         "states": \(states), "bounds": \(bounds), "sha256_hex": "\(sha)", "size_bytes": \(bytes.count)}
        """
    }

    private func cleanUp() {
        try? FileManager.default.removeItem(at: root)
        UserDefaults().removePersistentDomain(forName: defaultsName)
    }

    private func pass(_ connection: AeroNetwork, in other: AeroDataPackStore? = nil) async {
        let store = other ?? store
        await store.keepUpToDate(over: AsyncStream { stream in
            stream.yield(connection)
            stream.finish()
        })
        await settle(store)
    }

    private func settle(_ store: AeroDataPackStore) async {
        await store.productQueueTask?.value
        await store.sheetQueueTask?.value
    }

    /// Keys of everything on the device, read from the folders themselves.
    private var here: Set<String> {
        ChartSet.all.reduce(into: []) { all, set in
            all.formUnion(ChartSheets.installedSheetIds(set: set, root: store.root(of: set)).map { set.keyPrefix + $0 })
        }
    }

    private let flight = OfflineChoice(
        products: [.vfrCharts, .plates, .terrain],
        areas: [OfflineArea(id: "flight", title: "KEWR → KBOS", place: .named("us-nj"), until: endOfFlight)]
    )

    @Test("Without an area only the pilot's own files come, as they always did")
    func ownFilesAlone() async {
        defer { cleanUp() }
        store.subscriptions.keep(OfflineChoice(products: Set(OfflineProduct.allCases)))
        store.subscriptions.subscribe(sheets: ["los-angeles"])
        await pass(Self.free)
        #expect(here == ["los-angeles"])
        #expect(store.offlinePlan == .nothing)
        #expect(store.wantedSheets == store.subscriptions.sheets && store.wantedProducts == store.subscriptions.products)
        #expect(store.subscriptions.broughtByAreas.isEmpty)
    }

    @Test("An area brings its files, and takes them away when it has ended and the lists are here")
    func anAreaComesAndGoes() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        #expect(here.isEmpty)
        store.keep(flight)
        store.fetchForAreas()
        await settle(store)
        #expect(here == ["new-york", "dtpp/ne-2"], "terrain regions never come whole")
        #expect(store.offlinePlan.areas.first?.missingBytes == 0)

        await pass(Self.free)
        #expect(here.count == 2, "the flight is still ahead")

        // The next launch, after the flight: first without a connection, then with one.
        let later = try Self.makeStore(root: root, defaults: defaults, list: list)
        later.realClock = { Self.endOfFlight.addingTimeInterval(1) }
        #expect(later.subscriptions.offline == flight)
        await pass(AeroNetwork(isReachable: false, isMetered: false), in: later)
        #expect(here.count == 2, "a device without a connection keeps all it has")
        await pass(Self.metered, in: later)
        #expect(here.isEmpty)
        #expect(later.subscriptions.broughtByAreas.isEmpty)
        #expect(later.subscriptions.offline == OfflineChoice(products: flight.products), "and it leaves the list")
    }

    @Test("What another area or the pilot asks for stays when an area has ended")
    func anEndedAreaLeavesTheRest() async {
        defer { cleanUp() }
        let home = OfflineArea(id: "home", title: "New York", place: .named("us-ny"))
        let west = OfflineArea(id: "west", title: "California", place: .named("us-ca"), until: Self.endOfFlight)
        store.subscriptions.subscribe(sheets: ["los-angeles"])
        await pass(Self.free)
        store.keep(OfflineChoice(products: flight.products, areas: flight.areas + [west, home]))
        store.fetchForAreas()
        await settle(store)
        #expect(here == ["new-york", "dtpp/ne-2", "los-angeles"])

        store.realClock = { Self.endOfFlight.addingTimeInterval(1) }
        await pass(Self.metered)
        #expect(store.subscriptions.offline.areas == [home])
        #expect(here == ["new-york", "dtpp/ne-2", "los-angeles"])
        #expect(store.subscriptions.broughtByAreas == [.sheet("new-york"), .sheet("dtpp/ne-2")])
    }

    @Test("What the pilot keeps outlives the area, and what an area needs outlives the pilot's wish")
    func ownFilesAndAreas() async {
        defer { cleanUp() }
        store.subscriptions.subscribe(sheets: ["new-york"])
        await pass(Self.free)
        store.keep(flight)
        store.fetchForAreas()
        await settle(store)
        #expect(store.subscriptions.broughtByAreas == [.sheet("dtpp/ne-2")])
        store.keep(OfflineChoice(products: flight.products))
        store.fetchForAreas()
        #expect(here == ["new-york"])

        store.keep(flight)
        store.fetchForAreas()
        await settle(store)
        store.removeSheet(id: "new-york", in: .sectional)
        #expect(here.contains("new-york"), "the area still needs it")
        store.keep(OfflineChoice(products: flight.products))
        store.fetchForAreas()
        #expect(here.isEmpty)
    }

    @Test("A file that was here before the area is the pilot's own, also when it is not kept up to date")
    func filesFromBefore() async throws {
        defer { cleanUp() }
        store.subscriptions.subscribe(sheets: ["new-york"])
        await pass(Self.free)
        store.subscriptions.unsubscribe(sheets: ["new-york"])
        store.keep(flight)
        store.fetchForAreas()
        await settle(store)
        store.keep(OfflineChoice())
        store.fetchForAreas()
        #expect(here == ["new-york"])
    }

    @Test("Over a metered connection the files of a planned flight wait for a tap")
    func aPlannedFlightWaits() async {
        defer { cleanUp() }
        await pass(Self.metered)
        store.keep(flight)
        await settle(store)
        #expect(here.isEmpty && store.isWaitingForWiFi)
        store.fetchForAreas()
        #expect(store.cause(of: .sheet("new-york")) == .asked)
        await settle(store)
        #expect(here == ["new-york", "dtpp/ne-2"])
        #expect(!store.isWaitingForWiFi)
    }

    @Test("An area says how it stands, from before the lists are here until its files are")
    func howAnAreaStands() async throws {
        defer { cleanUp() }
        let area = try #require(flight.areas.first)
        let choice = OfflineChoice(products: [.vfrCharts, .plates], areas: [area])
        store.subscriptions.keep(choice)
        #expect(store.status(of: area).state == .unknown)
        await pass(Self.metered)
        let before = store.status(of: area)
        #expect(before.state == .missing && before.missingBytes == before.bytes && before.bytes > 0)
        #expect(try await store.cost(of: area).bytes == before.missingBytes)
        store.fetchForAreas(area)
        #expect(store.status(of: area).state == .running(done: 0, total: before.bytes))
        await settle(store)
        #expect(store.status(of: area).state == .complete)
        #expect(try await store.cost(of: area).bytes == 0)
    }

    @Test("Only the area that was tapped is fetched")
    func oneAreaAlone() async throws {
        defer { cleanUp() }
        await pass(Self.metered)
        let west = OfflineArea(id: "west", title: "California", place: .named("us-ca"))
        store.keep(OfflineChoice(products: [.vfrCharts], areas: flight.areas + [west]))
        store.fetchForAreas(west)
        await settle(store)
        #expect(here == ["los-angeles"])
        #expect(store.status(of: west).state == .complete && store.status(of: flight.areas[0]).state == .missing)
    }

    @Test("A tap on Add brings what its button said, and leaves alone what other areas lack")
    func addingAnArea() async throws {
        defer { cleanUp() }
        await pass(Self.metered)
        store.keep(OfflineChoice(products: [.vfrCharts], areas: flight.areas))
        let west = OfflineArea(id: "west", title: "California", place: .named("us-ca"))
        store.add(west, isCostAccepted: false)
        await settle(store)
        #expect(here.isEmpty && store.isWaitingForWiFi, "nobody knew what it costs")

        let cost = try await store.cost(of: west)
        store.add(west, isCostAccepted: true)
        await settle(store)
        #expect(here == ["los-angeles"])
        #expect(cost.bytes == store.bytesHere(of: .vfrCharts))
        #expect(store.subscriptions.offline.areas.map(\.id) == flight.areas.map(\.id) + ["west"])
        #expect(store.isWaitingForWiFi, "the planned flight still waits")
    }

    @Test("What nobody publishes in an area is named")
    func notPublishedThere() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        let germany = OfflineArea(id: "eu-de", title: "Germany", place: .named("eu-de"))
        store.keep(OfflineChoice(products: [.vfrCharts, .plates], areas: [germany]))
        store.fetchForAreas()
        #expect(store.status(of: germany).available.isEmpty)
        #expect(Set(store.status(of: germany).unavailable) == [.vfrCharts, .plates])
        #expect(Set(try await store.cost(of: germany).unavailable) == [.vfrCharts, .plates])
    }

    @Test("A failed file shows at its area, with the reason")
    func aFailureShows() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        try FileManager.default.removeItem(at: root.appendingPathComponent("sectional-new-york.chartpack"))
        store.keep(OfflineChoice(products: [.vfrCharts], areas: flight.areas))
        store.fetchForAreas()
        await settle(store)
        guard case .failed = store.status(of: flight.areas[0]).state else {
            Issue.record("it has to fail, and is \(store.status(of: flight.areas[0]).state)")
            return
        }
    }

    @Test("Switching a product off takes all of it, also what was chosen file by file, and nothing else")
    func aProductSwitchedOff() async {
        defer { cleanUp() }
        await pass(Self.free)
        store.downloadSheets(ids: ["los-angeles"], in: .sectional)
        store.keep(OfflineChoice(products: [.vfrCharts, .plates], areas: flight.areas))
        store.fetchForAreas()
        await settle(store)
        #expect(here == ["new-york", "los-angeles", "dtpp/ne-2"])
        #expect(store.ownFiles(of: .vfrCharts) == [.sheet("los-angeles")] && store.ownFiles(of: .plates).isEmpty)
        #expect(store.isForAreasOnly(.sheet("new-york")) && !store.isForAreasOnly(.sheet("los-angeles")))
        #expect(store.bytesHere(of: .vfrCharts) > 0)
        store.stopKeeping(.vfrCharts)
        #expect(here == ["dtpp/ne-2"])
        #expect(store.bytesHere(of: .vfrCharts) == 0 && store.subscriptions.sheets.isEmpty)
        #expect(store.subscriptions.offline.products == [.plates])
    }

    @Test("Removing an area takes its downloads out of the queue")
    func aRemovedAreaStopsItsDownloads() async {
        defer { cleanUp() }
        await pass(Self.free)
        store.keep(flight)
        store.fetchForAreas()
        #expect(store.activity.isBusy)
        store.keep(OfflineChoice())
        store.fetchForAreas()
        #expect(!store.activity.isBusy)
        await settle(store)
        #expect(here.isEmpty)
    }

    @Test("A choice that cannot be read deletes nothing")
    func anUnreadableChoice() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        store.keep(flight)
        store.fetchForAreas()
        await settle(store)
        defaults.set(Data("{\"areas\": 1}".utf8), forKey: "flightdeck.aeroData.offlineChoice")
        let later = try Self.makeStore(root: root, defaults: defaults, list: list)
        await pass(Self.free, in: later)
        #expect(here.count == 2)
    }

    @Test("The first launch switches on what was chosen file by file")
    func productsFromBefore() throws {
        defer { cleanUp() }
        store.subscriptions.set(.product(.faaIfrLow), subscribed: true)
        store.subscriptions.subscribe(sheets: ["dtpp/ne-2"])
        store.subscriptions.seedVersion = 4
        let later = try Self.makeStore(root: root, defaults: defaults, list: list)
        #expect(later.subscriptions.offline == OfflineChoice(products: [.ifrCharts, .plates]))
    }

    @Test("The plan is worked out once for each state")
    func thePlanIsKept() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        store.keep(flight)
        store.fetchForAreas()
        await settle(store)
        _ = store.offlinePlan
        let kept = try #require(store.offlineStateCache)
        #expect(store.isWanted(.sheet("new-york")) && !store.isWanted(.sheet("terrain-region/east")))
        store.offlineStateCache = AeroDataPackStore.OfflineState(inputs: kept.inputs, plan: .nothing, items: [])
        #expect(!store.isWanted(.sheet("new-york")), "asking again does not work it out again")
        store.subscriptions.subscribe(sheets: ["los-angeles"])
        #expect(store.isWanted(.sheet("new-york")), "a change does")
    }

    @Test("Areas are found by name")
    func namedAreas() {
        defer { cleanUp() }
        #expect(OfflineNamedArea.matching("new j").map(\.id) == ["us-nj"])
        #expect(OfflineNamedArea.matching("").count > 50)
    }
}
