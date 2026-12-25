import CryptoKit
import Foundation
import Testing
@testable import FlightDeckKit

/// A pack that was compiled wrongly is published again under a correction number.
@Suite("Corrected packs replace faulty ones of the same cycle")
@MainActor
struct PackCorrectionTests {
    private nonisolated static let reason = "KXYZ: the missed approach of ILS RWY 34 led to the wrong beacon."

    private struct Published {
        let bytes: Data
        var authority = AeroDataAuthority.faaCifp
        var correction: Int?
        var cid: String?

        var sha: String { SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined() }
        var correctionField: String {
            correction.map { #", "correction": {"number": \#($0), "reason": "\#(PackCorrectionTests.reason)"}"# } ?? ""
        }
    }

    private static let faulty = Published(bytes: Data("faulty".utf8))
    private static let corrected = Published(bytes: Data("corrected".utf8), correction: 1)

    private let root: URL
    private let defaultsName: String
    private let now: Date

    init() throws {
        defaultsName = "PackCorrectionTests.\(UUID().uuidString)"
        root = FileManager.default.temporaryDirectory.appendingPathComponent(defaultsName)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        now = try #require(AiracCycleGrid.parseIso8601Utc("2041-01-10T12:00:00Z"))
    }

    private func cleanUp() {
        try? FileManager.default.removeItem(at: root)
        UserDefaults().removePersistentDomain(forName: defaultsName)
    }

    private func store(resources: URL? = nil) throws -> AeroDataPackStore {
        let defaults = try #require(UserDefaults(suiteName: defaultsName))
        let store = AeroDataPackStore(
            storeDirectory: root.appendingPathComponent("AeroDataStore"),
            resourceDirectoryOverride: resources, subscriptionDefaults: defaults
        )
        // The copy of the list that has a fixed address is read from this folder.
        store.publicIpfsGatewayBaseUrls = [root.appendingPathComponent("ipfs").absoluteString]
        store.setReferenceUtcOverride(now)
        return store
    }

    /// Writes a list that offers `packs` for one cycle and returns where it is.
    private func list(_ packs: Published...) throws -> URL {
        let entries = try packs.map { pack in
            let file = root.appendingPathComponent("\(pack.sha).bin")
            try pack.bytes.write(to: file)
            return """
            {"authority": "\(pack.authority.rawValue)", "airac_code": "4101", "effective_date": "2041-01-03",
             "expires_date": "2041-01-31", "effective_from_utc": "2041-01-03T09:01:00Z",
             "effective_until_utc": "2041-01-31T09:01:00Z", "file": "\(pack.authority.expectedFileName)",
             "url": "\(file.absoluteString)", "sha256_hex": "\(pack.sha)", "size_bytes": \(pack.bytes.count)
             \(pack.cid.map { #", "ipfs_cid": "\#($0)""# } ?? "")\(pack.correctionField)}
            """
        }
        let url = root.appendingPathComponent("list-\(UUID().uuidString).json")
        try Data(#"{"entries": [\#(entries.joined(separator: ","))]}"#.utf8).write(to: url)
        return url
    }

    private func publishCopy(_ list: URL?) throws {
        let folder = root.appendingPathComponent("ipfs")
        try? FileManager.default.removeItem(at: folder)
        guard let list else { return }
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try FileManager.default.copyItem(
            at: list, to: folder.appendingPathComponent(AeroDataPackStore.defaultIpfsManifestCid)
        )
    }

    private func check(_ store: AeroDataPackStore, live: URL? = nil, copy: URL? = nil) async throws {
        try publishCopy(copy)
        await store.refreshRemoteCatalog(primaryUrl: live, fallbackUrl: nil)
    }

    private func sync(_ store: AeroDataPackStore, live: URL? = nil, copy: URL? = nil) async throws {
        try publishCopy(copy)
        await store.syncFromManifest(primaryUrl: live, fallbackUrl: nil, onlyAuthorities: [.faaCifp])
    }

    private func active(_ store: AeroDataPackStore) throws -> InstalledAeroPack {
        try #require(store.validity(for: .faaCifp).activePack)
    }

    @Test("A correction is due at launch, replaces the pack at a path of its own, and is not taken back")
    func correctionReplacesThePack() async throws {
        defer { cleanUp() }
        let store = try store()
        try await sync(store, live: try list(Self.faulty))
        let before = try active(store)
        #expect(before.sha256Hex == Self.faulty.sha)
        #expect(before.correction == nil)

        // The correction counts from any list, also from a copy.
        try await check(store, live: try list(Self.faulty))
        #expect(store.pendingCorrection(for: .faaCifp) == nil)
        #expect(!store.isSyncDue(for: .faaCifp, at: now))
        let both = try list(Self.faulty, Self.corrected)
        try await check(store, copy: both)
        #expect(store.pendingCorrection(for: .faaCifp)?.reason == Self.reason)
        #expect(store.isSyncDue(for: .faaCifp, at: now))

        try await sync(store, copy: both)
        let after = try active(store)
        #expect(after.sha256Hex == Self.corrected.sha)
        #expect(after.correction == AeroPackCorrection(number: 1, reason: Self.reason))
        #expect(after.filePath != before.filePath, "readers know a pack by its path")
        #expect(try Data(contentsOf: URL(fileURLWithPath: after.filePath)) == Self.corrected.bytes)
        #expect(!FileManager.default.fileExists(atPath: before.filePath))
        #expect(store.pendingCorrection(for: .faaCifp) == nil)
        #expect(!store.isSyncDue(for: .faaCifp, at: now))

        try await sync(store, live: try list(Self.faulty))
        #expect(try active(store) == after, "a list without the correction must not take it back")

        let relaunched = try self.store()
        #expect(try active(relaunched).correction?.number == 1)
        #expect(try active(relaunched).sha256Hex == Self.corrected.sha)
    }

    @Test("A replaced pack stays on the disk until the index names the one that replaces it")
    func unwrittenIndexKeepsTheReplacedPack() async throws {
        defer { cleanUp() }
        let store = try store()
        try await sync(store, live: try list(Self.faulty))
        let before = try active(store)

        // A file that is marked immutable can be neither written nor replaced, as on a full disk.
        let index = root.appendingPathComponent("AeroDataStore/store_index.json")
        try FileManager.default.setAttributes([.immutable: true], ofItemAtPath: index.path)
        defer { try? FileManager.default.setAttributes([.immutable: false], ofItemAtPath: index.path) }
        try await sync(store, live: try list(Self.corrected))
        #expect(try active(store).sha256Hex == Self.corrected.sha)
        #expect(FileManager.default.fileExists(atPath: before.filePath))

        // The next launch reads the index as it was, and gets the correction again.
        try FileManager.default.setAttributes([.immutable: false], ofItemAtPath: index.path)
        let relaunched = try self.store()
        #expect(try active(relaunched).sha256Hex == Self.faulty.sha)
        try await sync(relaunched, live: try list(Self.corrected))
        #expect(try active(relaunched).sha256Hex == Self.corrected.sha)
        #expect(!FileManager.default.fileExists(atPath: before.filePath))
        #expect(try active(try self.store()).sha256Hex == Self.corrected.sha)
    }

    @Test("A cancelled sync keeps the packs that came in before it", arguments: [false, true])
    func cancelledSyncKeepsWhatCameIn(whileTheNextLoads: Bool) async throws {
        defer { cleanUp() }
        let store = try store()
        try await sync(store, live: try list(Self.faulty))
        let before = try active(store)

        let plates = Published(bytes: Data("plates".utf8), authority: .faaDtpp)
        let both = try list(Self.corrected, plates)
        try publishCopy(nil)
        let running = Task {
            await store.syncFromManifest(primaryUrl: both, fallbackUrl: nil, onlyAuthorities: [.faaCifp, .faaDtpp])
        }
        // The procedures come first. Once they are installed, the state changes next when the
        // plates begin to load.
        withObservationTracking { _ = store.installedPacks } onChange: {
            MainActor.assumeIsolated {
                guard whileTheNextLoads else { return running.cancel() }
                withObservationTracking { _ = store.syncState } onChange: { running.cancel() }
            }
        }
        await running.value
        #expect(running.isCancelled)
        #expect(try active(store).sha256Hex == Self.corrected.sha)
        #expect(store.validity(for: .faaDtpp).activePack == nil)

        #expect(try active(try self.store()).sha256Hex == Self.corrected.sha, "the next launch has to know it")
        #expect(!FileManager.default.fileExists(atPath: before.filePath))
    }

    @Test("Data the FAA posts again is due at launch from a live list, and a copy that differs is reported")
    func postedAgain() async throws {
        defer { cleanUp() }
        let store = try store()
        let postedAgain = Published(bytes: Data("posted again".utf8))
        try await sync(store, live: try list(Self.faulty))
        try await check(store, live: try list(postedAgain), copy: try list(Self.faulty))
        #expect(store.isSyncDue(for: .faaCifp, at: now))
        #expect(store.pendingCorrection(for: .faaCifp) == nil)
        await store.syncFromManifest(primaryUrl: nil, fallbackUrl: try list(postedAgain), onlyAuthorities: [.faaCifp])
        #expect(try active(store).sha256Hex == postedAgain.sha, "the second address of the publisher is live too")
        #expect(!store.isSyncDue(for: .faaCifp, at: now), "nothing is left to fetch at the next launch")

        try await sync(store, copy: try list(Self.faulty))
        #expect(try active(store).sha256Hex == postedAgain.sha)
        guard case .synced(let summary, _) = store.syncState else {
            Issue.record("the sync must end: \(store.syncState)")
            return
        }
        #expect(summary.contains("The lists disagree about 1."), "\(summary)")
        #expect(!store.isSyncDue(for: .faaCifp, at: now), "a copy that differs must not download at launch")
    }

    @Test("A corrected pack that came with the app is used before an uncorrected download")
    func correctedSeedWins() async throws {
        defer { cleanUp() }
        try await sync(try store(), live: try list(Self.faulty))
        let resources = root.appendingPathComponent("resources")
        try FileManager.default.createDirectory(at: resources, withIntermediateDirectories: true)
        try Self.corrected.bytes.write(to: resources.appendingPathComponent("cifp_procedures.bin"))
        for (pack, isSeedUsed) in [(Self.corrected, true), (Published(bytes: Self.corrected.bytes), false)] {
            let manifest = """
            {"airac_code": "4101", "effective_date": "2041-01-03", "expires_date": "2041-01-31",
             "effective_from_utc": "2041-01-03T09:01:00Z", "effective_until_utc": "2041-01-31T09:01:00Z",
             "cifp_binary": {"sha256_hex": "\(pack.sha)", "size_bytes": \(pack.bytes.count)}\(pack.correctionField)}
            """
            try Data(manifest.utf8).write(to: resources.appendingPathComponent("cifp_faa_cifp.json"))
            let used = try active(try store(resources: resources))
            #expect(used.isBundledSeed == isSeedUsed)
            #expect(used.correction?.number == (isSeedUsed ? 1 : nil))
        }
    }

    @Test("The correction of a list entry survives being written and read again")
    func entryRoundTrip() throws {
        defer { cleanUp() }
        let entries = AeroDataPackStore.parseRemoteManifestEntries(try Data(contentsOf: list(Self.faulty, Self.corrected)))
        #expect(entries.map(\.correction?.number) == [nil, 1])
        let again = AeroDataPackStore.parseRemoteManifestEntries(try JSONEncoder().encode(entries))
        #expect(again == entries)
    }

    @Test("An entry with an IPFS address keeps the correction that another list gives the same pack")
    func mergedEntryKeepsTheCorrection() throws {
        defer { cleanUp() }
        let entries = { AeroDataPackStore.parseRemoteManifestEntries(try Data(contentsOf: $0)) }
        var merged = try entries(list(Self.corrected))
        let addressed = Published(bytes: Self.corrected.bytes, cid: "bafy")
        AeroDataPackStore.mergeManifestEntries(&merged, incoming: try entries(list(addressed)))
        #expect(merged.map(\.cid) == ["bafy"])
        #expect(merged.map(\.correction?.number) == [1])

        // Of two numbers for one pack the higher counts, whichever list comes first.
        let second = try entries(list(Published(bytes: Self.corrected.bytes, correction: 2)))
        AeroDataPackStore.mergeManifestEntries(&merged, incoming: second)
        #expect(merged.map(\.correction?.number) == [2])
        AeroDataPackStore.mergeManifestEntries(&merged, incoming: try entries(list(Self.corrected)))
        #expect(merged.map(\.correction?.number) == [2])
    }
}
