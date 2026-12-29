import CryptoKit
import Foundation
import Testing
@testable import FlightDeckKit

/// The archive with the terrain of the pilot's areas, made out of small published ones.
@Suite("Terrain of areas")
@MainActor
struct AreaTerrainTests {
    private static let clock = Date(timeIntervalSince1970: 2_241_000_000) // 2041-01-05
    private static let free = AeroNetwork(isReachable: true, isMetered: false)
    private static let metered = AeroNetwork(isReachable: true, isMetered: true)

    private let root: URL
    private let defaultsName: String
    private let store: AeroDataPackStore

    init() throws {
        defaultsName = "AreaTerrainTests.\(UUID().uuidString)"
        root = FileManager.default.temporaryDirectory.appendingPathComponent(defaultsName)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let defaults = try #require(UserDefaults(suiteName: defaultsName))
        AeroSubscriptions(defaults: defaults).seedVersion = 5
        store = AeroDataPackStore(
            storeDirectory: root.appendingPathComponent("store"), subscriptionDefaults: defaults,
            referenceUtcOverride: AiracCycleGrid.parseIso8601Utc("2041-01-10T12:00:00Z")
        )
        store.publicIpfsGatewayBaseUrls = []
        store.listUrls = (primary: root.appendingPathComponent("list.json"), fallback: nil)
        store.realClock = { Self.clock }
        try publish(edition: "2040-06")
    }

    private func cleanUp() {
        try? FileManager.default.removeItem(at: root)
        UserDefaults().removePersistentDomain(forName: defaultsName)
    }

    // MARK: What is published

    /// The world to zoom 2, and the western and eastern half of the map from zoom 3 to 6.
    private func publish(edition: String) throws {
        let half = 32
        let entries = [
            try publish(.terrainGlobal, "world", edition, [-180, -85, 180, 85], zooms: 0...2) { _ in true },
            try publish(.terrainRegions, "west", edition, [-180, -85, 0, 85], zooms: 3...6) { $0.x << (6 - $0.z) < half },
            try publish(.terrainRegions, "east", edition, [0, -85, 180, 85], zooms: 3...6) { $0.x << (6 - $0.z) >= half },
        ]
        try Data("{\"entries\": [\(entries.joined(separator: ","))]}".utf8).write(to: root.appendingPathComponent("list.json"))
    }

    private func publish(
        _ set: ChartSet, _ id: String, _ edition: String, _ bounds: [Double], zooms: ClosedRange<Int>, where isIn: (Tile) -> Bool
    ) throws -> String {
        let bytes = TestArchive.make(Tile.all(zooms).filter(isIn), zooms: zooms) { Self.picture($0, edition) }
        let file = root.appendingPathComponent("dem-\(id)-\(edition).pmtiles")
        try bytes.write(to: file)
        let sha = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
        return """
        {"authority": "\(set.manifestAuthority)", "airac_code": "4006",
         "effective_date": "\(edition)-01", "expires_date": "2042-06-01",
         "effective_from_utc": "\(edition)-01T00:00:00Z", "effective_until_utc": "2042-06-01T00:00:00Z",
         "file": "dem-\(id).pmtiles", "url": "\(file.absoluteString)", "title": "\(id)",
         "bounds": \(bounds), "sha256_hex": "\(sha)", "size_bytes": \(bytes.count)}
        """
    }

    /// Takes the published archives off the net, and leaves the list.
    private func unpublish() throws {
        for file in try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil)
        where file.pathExtension == "pmtiles" {
            try FileManager.default.removeItem(at: file)
        }
    }

    /// A tile that names itself, in the frame of a WebP picture.
    private static func picture(_ tile: Tile, _ edition: String) -> Data {
        let text = Data("WEBP \(edition) \(tile.z)/\(tile.x)/\(tile.y)".utf8)
        let size = UInt32(text.count)
        return Data("RIFF".utf8) + withUnsafeBytes(of: size.littleEndian) { Data($0) } + text
    }

    // MARK: What is here

    private func terrain(_ edition: String = "2040-06") -> Set<Tile> {
        let tiles = TerrainTiles()
        tiles.configure(paths: store.installedTerrainPaths())
        return Set(Tile.all(0...6).filter { tiles.tileData(z: $0.z, x: $0.x, y: $0.y) == Self.picture($0, edition) })
    }

    private func pass(_ connection: AeroNetwork) async {
        await store.keepUpToDate(over: AsyncStream { stream in
            stream.yield(connection)
            stream.finish()
        })
        await settle()
    }

    private func settle() async {
        await store.sheetQueueTask?.value
        await store.areaTerrainTask?.value
    }

    private static let first = OfflineArea(
        id: "first", title: "First flight", place: .around(centre: [50, 10], radiusNm: 100),
        until: clock.addingTimeInterval(3600)
    )
    private static let second = OfflineArea(
        id: "second", title: "Second flight", place: .around(centre: [50, 2], radiusNm: 300)
    )

    private func choice(_ areas: OfflineArea...) -> OfflineChoice { OfflineChoice(products: [.terrain], areas: areas) }

    // MARK: Tests

    @Test("Only the tiles of the area come, of every zoom")
    func onlyTheTilesOfTheArea() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        let toFetch = try await store.terrainToFetch(for: choice(Self.first))
        store.keep(choice(Self.first))
        store.fetchForAreas()
        #expect(store.activity.phase(of: .areaTerrain) == .queued)
        await settle()
        #expect(store.activity.phase(of: .areaTerrain) == nil && !store.activity.isBusy)
        let here = terrain()
        // Frankfurt lies in 33/21 of zoom 6; Sydney in none of the tiles.
        #expect(here.isSuperset(of: [Tile(z: 0, x: 0, y: 0), Tile(z: 2, x: 2, y: 1), Tile(z: 6, x: 33, y: 21)]))
        #expect(!here.contains(Tile(z: 6, x: 58, y: 38)) && !here.contains(Tile(z: 3, x: 7, y: 4)))
        #expect(here.count < 40)
        #expect(store.hasTerrain(of: Self.first) && !store.hasTerrain(of: Self.second))
        // The size said before is what is stored, but for the header and the directory of a few tiles.
        #expect((128...1_000).contains(store.areaTerrainBytes - toFetch))
        let left = try await store.terrainToFetch(for: choice(Self.first))
        #expect(left == 0)
        #expect(ChartSheets.installedSheetIds(set: .terrainRegions, root: store.root(of: .terrainRegions)).isEmpty)
    }

    @Test("When one of two overlapping areas ends, every tile of the other stays, without a connection to its source")
    func anEndedAreaTakesNothingFromAnother() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        store.keep(choice(Self.second))
        store.fetchForAreas()
        await settle()
        let ofSecond = terrain()
        store.keep(choice(Self.first, Self.second))
        store.fetchForAreas()
        await settle()
        #expect(terrain().isStrictSuperset(of: ofSecond))

        try unpublish()
        store.realClock = { Self.clock.addingTimeInterval(7200) }
        await pass(Self.metered)
        #expect(terrain() == ofSecond, "what is only thrown away needs no Wi-Fi either")
        #expect(!store.isWaitingForWiFi)
        let files = try FileManager.default.contentsOfDirectory(atPath: store.areaTerrainDirectory.path)
        #expect(files.count == 2, "the archive and its description")

        store.keep(OfflineChoice())
        store.fetchForAreas()
        #expect(terrain().isEmpty && store.areaTerrain == nil)
    }

    @Test("The archive is found again at the next launch")
    func foundAgain() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        store.keep(choice(Self.first))
        store.fetchForAreas()
        await settle()
        let made = try #require(store.areaTerrain)
        let found = try #require(AreaTerrain.find(in: store.areaTerrainDirectory))
        #expect(found.contents == made.contents && found.source.bytes == made.source.bytes)
        #expect(found.file.lastPathComponent == made.file.lastPathComponent)
    }

    @Test("Over a metered connection it waits for a tap")
    func waitsForATap() async {
        defer { cleanUp() }
        await pass(Self.metered)
        store.keep(choice(Self.first))
        await settle()
        #expect(terrain().isEmpty && store.isWaitingForWiFi)
        store.fetchForAreas()
        #expect(store.cause(of: .areaTerrain) == .asked)
        await settle()
        #expect(!terrain().isEmpty && !store.isWaitingForWiFi)
        #expect(store.cause(of: .areaTerrain) == .automatic, "the wish is met")
    }

    @Test("A stopped transfer stays stopped until it is asked for")
    func stopped() async {
        defer { cleanUp() }
        await pass(Self.free)
        store.keep(choice(Self.first))
        store.fetchForAreas()
        store.stopAreaTerrain()
        #expect(!store.activity.isBusy)
        await pass(Self.free)
        #expect(terrain().isEmpty)
        store.fetchForAreas()
        await settle()
        #expect(!terrain().isEmpty)
    }

    @Test("A new edition replaces the old one, which stays as long as the new one does not come")
    func aNewEdition() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        store.keep(choice(Self.first))
        store.fetchForAreas()
        await settle()
        let old = terrain()

        try publish(edition: "2040-12")
        try unpublish()
        await store.refreshRemoteCatalog(primaryUrl: store.listUrls.primary, fallbackUrl: nil)
        await pass(Self.free)
        #expect(terrain() == old)
        guard case .failed = store.activity.phase(of: .areaTerrain) else {
            Issue.record("a transfer that fails says so")
            return
        }

        try publish(edition: "2040-12")
        store.fetchForAreas()
        await settle()
        #expect(terrain("2040-12") == old && terrain().isEmpty)
    }

    @Test("A region that is here whole is not cut, and is cut again once it is gone")
    func aWholeRegion() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        store.downloadSheets(ids: ["east"], in: .terrainRegions)
        await settle()
        store.keep(choice(Self.second))
        store.fetchForAreas()
        await settle()
        let all = terrain()
        let file = try #require(store.areaTerrain).file
        let cut = try #require(PmtilesArchiveReader(filePath: file.path))
        #expect(cut.tileData(z: 6, x: 33, y: 21) == nil && cut.tileData(z: 6, x: 31, y: 21) != nil)
        store.removeSheet(id: "east", in: .terrainRegions)
        store.fetchForAreas()
        await settle()
        #expect(terrain().contains(Tile(z: 6, x: 33, y: 21)) && terrain().isStrictSubset(of: all))
    }

    @Test("The terrain of all areas is one file, so adding one says what it costs with that of the others")
    func addingAnAreaBringsAllTerrain() async throws {
        defer { cleanUp() }
        await pass(Self.metered)
        store.keep(choice(Self.first))
        await settle()
        #expect(!store.hasTerrain(of: Self.first))
        let cost = try await store.cost(of: Self.second)
        #expect(try await cost.bytes == store.terrainToFetch(for: choice(Self.first, Self.second)))
        store.add(Self.second, isCostAccepted: true)
        await settle()
        #expect(store.hasTerrain(of: Self.first) && store.hasTerrain(of: Self.second))
    }

    @Test("The size of an area is known before it is added, and its share of the archive after")
    func sizes() async throws {
        defer { cleanUp() }
        await pass(Self.free)
        store.subscriptions.keep(OfflineChoice(products: [.terrain]))
        let cost = try await store.cost(of: Self.first)
        #expect(cost.bytes > 0 && cost.unavailable.isEmpty && cost.roomThatIsTooLittle == nil)
        store.keep(choice(Self.first))
        store.fetchForAreas()
        await settle()
        let first = try #require(await store.terrainBytes(of: Self.first))
        // Beside the tiles an archive has an index.
        #expect((0...1_000).contains(store.areaTerrainBytes - first) && first <= cost.bytes)
        #expect(await store.terrainBytes(of: Self.second) == nil)

        let more = try await store.cost(of: Self.second)
        store.keep(choice(Self.first, Self.second))
        store.fetchForAreas()
        await settle()
        let second = try #require(await store.terrainBytes(of: Self.second))
        #expect(await store.terrainBytes(of: Self.first) == first, "another area changes nothing")
        #expect(more.bytes < second, "tiles of both areas come once")

        store.freeRoom = { 200_000_010 }
        let far = OfflineArea(id: "far", title: "Far", place: .around(centre: [0, -60], radiusNm: 1_000))
        #expect(try await store.cost(of: far).roomThatIsTooLittle == 10)
    }

    @Test("Without enough space nothing starts, and the reason is said")
    func noRoom() async {
        defer { cleanUp() }
        store.freeRoom = { 1_000_000 }
        await pass(Self.free)
        store.keep(choice(Self.first))
        store.fetchForAreas()
        await settle()
        #expect(terrain().isEmpty)
        guard case .failed(let reason) = store.activity.phase(of: .areaTerrain) else {
            Issue.record("it has to fail")
            return
        }
        #expect(reason.hasPrefix("Not enough space"))
    }

    @Test("An archive with a tile that is cut short is refused")
    func aDamagedTile() throws {
        defer { cleanUp() }
        let file = root.appendingPathComponent("damaged.pmtiles")
        let whole = Self.picture(Tile(z: 0, x: 0, y: 0), "2040-06")
        for (isDamaged, tile) in [(false, whole), (true, whole.dropLast())] {
            try TestArchive.make([Tile(z: 0, x: 0, y: 0)], zooms: 0...0) { _ in tile }.write(to: file)
            let archive = try #require(PmtilesArchiveReader(filePath: file.path))
            #expect(archive.holdsOnlyWholePictures() == !isDamaged)
        }
    }
}

/// Reading parts of an archive from a server.
@Suite("Parts of published archives", .serialized)
struct TileArchiveReadsTests {
    private static let url = URL(string: "https://terrain.test/dem.pmtiles")!
    private let source = TileArchiveSource(url: url, bytes: 1000)

    private func read(_ answers: [RangeServer.Answer]) async throws -> Data {
        RangeServer.answers.withLock { $0 = answers }
        RangeServer.asked.withLock { $0 = [] }
        let configuration = AeroTransferCause.asked.configuration()
        configuration.protocolClasses = [RangeServer.self]
        let session = URLSession(configuration: configuration)
        defer { session.invalidateAndCancel() }
        return try await TileArchiveReads(session: session).read(source, offset: 10, length: 4)
    }

    private static func part(of total: Int) -> RangeServer.Answer {
        RangeServer.Answer(status: 206, headers: ["Content-Range": "bytes 10-13/\(total)"], body: Data("tile".utf8))
    }

    @Test("The asked bytes come")
    func theAskedBytes() async throws {
        #expect(try await read([Self.part(of: 1000)]) == Data("tile".utf8))
        #expect(RangeServer.asked.withLock { $0 } == ["bytes=10-13"])
    }

    @Test("A whole archive, or a part of another edition, is refused")
    func refused() async throws {
        for answer in [RangeServer.Answer(status: 200, headers: [:], body: Data(count: 1000)), Self.part(of: 999)] {
            await #expect(throws: AreaTerrain.Failure.changedArchive) { try await read([answer]) }
        }
        await #expect(throws: (any Error).self) { try await read([RangeServer.Answer(status: 404, headers: [:], body: Data())]) }
    }

    @Test("A server that is busy is asked again")
    func busy() async throws {
        let busy = RangeServer.Answer(status: 429, headers: ["Retry-After": "1"], body: Data())
        #expect(try await read([busy, Self.part(of: 1000)]) == Data("tile".utf8))
    }
}
