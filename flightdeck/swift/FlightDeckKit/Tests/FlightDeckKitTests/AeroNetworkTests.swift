import CryptoKit
import Foundation
import Testing
@testable import FlightDeckKit

/// The app fetches new editions by itself only over a connection that costs nothing.
@Suite("Downloads and metered connections")
@MainActor
struct AeroNetworkTests {
    private let root: URL
    private let defaultsName: String
    private let store: AeroDataPackStore

    /// A store that keeps the procedures and has none, with one edition published.
    init() throws {
        defaultsName = "AeroNetworkTests.\(UUID().uuidString)"
        root = FileManager.default.temporaryDirectory.appendingPathComponent(defaultsName)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let file = root.appendingPathComponent("published.bin")
        let bytes = Data("procedures".utf8)
        try bytes.write(to: file)
        let sha = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
        let list = root.appendingPathComponent("list.json")
        try Data("""
        {"entries": [{"authority": "\(AeroDataAuthority.faaCifp.rawValue)", "airac_code": "4101",
         "effective_date": "2041-01-03", "expires_date": "2041-01-31",
         "effective_from_utc": "2041-01-03T09:01:00Z", "effective_until_utc": "2041-01-31T09:01:00Z",
         "file": "\(AeroDataAuthority.faaCifp.expectedFileName)", "url": "\(file.absoluteString)",
         "sha256_hex": "\(sha)", "size_bytes": \(bytes.count)}]}
        """.utf8).write(to: list)

        let defaults = try #require(UserDefaults(suiteName: defaultsName))
        let subscriptions = AeroSubscriptions(defaults: defaults)
        subscriptions.set(.product(.faaCifp), subscribed: true)
        subscriptions.seedVersion = 4
        store = AeroDataPackStore(
            storeDirectory: root.appendingPathComponent("store"), subscriptionDefaults: defaults,
            referenceUtcOverride: AiracCycleGrid.parseIso8601Utc("2041-01-10T12:00:00Z")
        )
        store.publicIpfsGatewayBaseUrls = []
        store.listUrls = (primary: list, fallback: nil)
        store.removeOrOffloadPack(for: .faaCifp)
    }

    private func cleanUp() {
        try? FileManager.default.removeItem(at: root)
        UserDefaults().removePersistentDomain(forName: defaultsName)
    }

    private func pass(_ connections: AeroNetwork...) async {
        await store.keepUpToDate(over: AsyncStream { stream in
            connections.forEach { stream.yield($0) }
            stream.finish()
        })
        await store.productQueueTask?.value
    }

    private var isHere: Bool { store.validity(for: .faaCifp).isValidForUse }

    @Test("A new edition waits while the connection is metered, and comes with the next that is not")
    func automaticDownloadsWait() async {
        defer { cleanUp() }
        await pass(AeroNetwork(isReachable: false, isMetered: false))
        #expect(!isHere)
        #expect(store.lastCatalogCheckUtc == nil)

        await pass(AeroNetwork(isReachable: true, isMetered: true))
        #expect(store.lastCatalogCheckUtc != nil, "what there is to fetch is looked up")
        #expect(!isHere)
        #expect(!store.activity.isBusy)
        #expect(store.isWaitingForWiFi)

        await pass(AeroNetwork(isReachable: true, isMetered: false))
        #expect(isHere)
        #expect(!store.isWaitingForWiFi)
        await pass(AeroNetwork(isReachable: true, isMetered: true))
        #expect(!store.isWaitingForWiFi, "nothing is left to fetch")
    }

    @Test("A start without a connection knows what was published the last time, and deletes nothing for it")
    func listsAreKept() async throws {
        defer { cleanUp() }
        await pass(AeroNetwork(isReachable: true, isMetered: false))
        let listed = store.availableRemoteEntries[.faaCifp]?.map(\.sha256)
        #expect(listed?.count == 1)

        let next = try storeAfterStart(at: "2041-01-30T12:00:00Z")
        #expect(!next.hasPublishedLists)
        await next.keptCatalogRead?.value
        #expect(next.hasPublishedLists)
        #expect(next.availableRemoteEntries[.faaCifp]?.map(\.sha256) == listed)
        #expect(next.availableRemoteEntries[.faaCifp]?.contains(where: \.isFromLiveList) == false)
        #expect(next.lastCatalogCheckUtc == nil, "the publisher was not asked")
        #expect(next.listsReadAtUtc == store.listsReadAtUtc, "their age is that of the answer")
        next.removeWhatNothingAsksFor()
        #expect(next.validity(for: .faaCifp).isValidForUse)
    }

    @Test("Kept lists are not used once the editions they name have ended")
    func outdatedListsAreNotUsed() async throws {
        defer { cleanUp() }
        await pass(AeroNetwork(isReachable: true, isMetered: false))
        let next = try storeAfterStart(at: "2041-01-31T09:01:00Z")
        await next.keptCatalogRead?.value
        #expect(!next.hasPublishedLists, "what a flight lacks is not known then")
        #expect(next.listsReadAtUtc == nil)
    }

    @Test("A check that nobody answers is none, also with copies of some lists on the device")
    func copiesAreNoAnswer() async throws {
        defer { cleanUp() }
        await pass(AeroNetwork(isReachable: true, isMetered: false))
        let copies = root.appendingPathComponent("store/ipns-cache")
        try FileManager.default.createDirectory(at: copies, withIntermediateDirectories: true)
        let name = try #require(AeroDataPackStore.productIpnsNames.keys.first { $0 != AeroDataAuthority.faaCifp.rawValue })
        let list = String(decoding: try Data(contentsOf: root.appendingPathComponent("list.json")), as: UTF8.self)
        try Data(list.replacingOccurrences(of: AeroDataAuthority.faaCifp.rawValue, with: name).utf8)
            .write(to: copies.appendingPathComponent("\(name).json"))

        let kept = root.appendingPathComponent("store/published-lists.json")
        for isKept in [true, false] {
            if !isKept { try FileManager.default.removeItem(at: kept) }
            let next = try storeAfterStart(at: "2041-01-10T12:00:00Z")
            next.publicIpfsGatewayBaseUrls = []
            next.listUrls = (primary: root.appendingPathComponent("nowhere.json"), fallback: nil)
            await next.keepUpToDate(over: AsyncStream { stream in
                stream.yield(AeroNetwork(isReachable: true, isMetered: false))
                stream.finish()
            })
            #expect(next.lastCatalogCheckUtc == nil)
            #expect(next.listsReadAtUtc == (isKept ? store.listsReadAtUtc : nil))
            #expect((next.availableRemoteEntries[.faaCifp] != nil) == isKept, "what was published stays known")
            #expect(FileManager.default.fileExists(atPath: kept.path) == isKept)
        }
    }

    private func storeAfterStart(at date: String) throws -> AeroDataPackStore {
        AeroDataPackStore(
            storeDirectory: root.appendingPathComponent("store"),
            subscriptionDefaults: try #require(UserDefaults(suiteName: defaultsName)),
            referenceUtcOverride: AiracCycleGrid.parseIso8601Utc(date)
        )
    }

    @Test("What the pilot asks for comes over any connection, and only that once")
    func askedDownloadsDoNotWait() async {
        defer { cleanUp() }
        #expect(store.cause(of: .product(.faaCifp)) == .automatic)
        await pass(AeroNetwork(isReachable: true, isMetered: true))
        store.updateAllSubscriptions()
        #expect(store.cause(of: .product(.faaCifp)) == .asked)
        #expect(!store.isWaitingForWiFi)
        await store.productQueueTask?.value
        #expect(isHere)
        #expect(store.cause(of: .product(.faaCifp)) == .automatic)

        store.downloadProduct(.faaCifp)
        store.stopAllDownloads()
        #expect(store.cause(of: .product(.faaCifp)) == .automatic, "stopping takes the wish back")
        #expect(!store.stoppedDownloads.isEmpty)
        store.downloadProduct(.faaCifp)
        #expect(store.stoppedDownloads.isEmpty, "asking for it takes the stop back")
    }

    @Test("A download the pilot stopped does not come back with the next connection")
    func stoppedDownloadsStayStopped() async {
        defer { cleanUp() }
        let free = AeroNetwork(isReachable: true, isMetered: false)
        store.downloadProduct(.faaCifp)
        store.stopAllDownloads()
        await pass(free, AeroNetwork(isReachable: true, isMetered: true), free)
        #expect(!isHere)
        #expect(!store.isWaitingForWiFi, "what was stopped is not waited for")

        store.updateAllSubscriptions()
        await store.productQueueTask?.value
        #expect(isHere)
    }

    @Test("The system itself keeps an automatic transfer off a metered connection")
    func requestsCarryTheirCause() {
        defer { cleanUp() }
        let automatic = AeroTransferCause.automatic.configuration()
        #expect(!automatic.allowsExpensiveNetworkAccess && !automatic.allowsConstrainedNetworkAccess)
        let asked = AeroTransferCause.asked.configuration()
        #expect(asked.allowsExpensiveNetworkAccess && asked.allowsConstrainedNetworkAccess)

        // What the system answers when it refuses, and what it answers without a connection.
        let refused = URLError(.notConnectedToInternet, userInfo: [
            NSURLErrorNetworkUnavailableReasonKey: URLError.NetworkUnavailableReason.expensive.rawValue,
        ])
        #expect(AeroTransferCause.isHeldBack(refused))
        #expect(!AeroTransferCause.isHeldBack(URLError(.notConnectedToInternet)))
        #expect(!AeroTransferCause.isHeldBack(CancellationError()))
    }

    @Test("A transfer that is held back leaves the queue without a failure")
    func heldBackIsNoFailure() {
        defer { cleanUp() }
        let item = AeroDownloadItem.product(.faaCifp)
        store.activity[item] = .downloading(0.4)
        store.activity.enqueueEntry(AeroDownloadQueueEntry(
            id: "entry", item: item, title: "", category: "", totalBytes: 10
        ))
        store.holdBack(item, entryId: "entry")
        #expect(store.activity.phase(of: item) == nil)
        #expect(!store.activity.isBusy)
        #expect(store.isWaitingForWiFi)
    }
}
