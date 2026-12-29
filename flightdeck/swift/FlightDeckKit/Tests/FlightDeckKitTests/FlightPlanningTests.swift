import CoreGraphics
import FlightDeckAuth
import flightdeck_ffiFFI
import Foundation
import ImageIO
import Observation
import os
import Testing
import UniformTypeIdentifiers
@testable import FlightDeckKit

/// Answers requests by address and remembers them.
private actor StubNetwork {
    typealias Answer = @Sendable (URL) -> (status: Int, body: Data, headers: [String: String])

    private(set) var asked: [URL] = []
    private(set) var userAgents: Set<String> = []
    private let answer: Answer

    init(_ answer: @escaping Answer) { self.answer = answer }

    func respond(_ request: URLRequest) throws -> (Data, URLResponse) {
        guard let url = request.url else { throw URLError(.badURL) }
        asked.append(url)
        userAgents.insert(request.value(forHTTPHeaderField: "User-Agent") ?? "")
        let (status, body, headers) = answer(url)
        let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: nil, headerFields: headers)
        return (body, try #require(response))
    }

    nonisolated var transport: FlightWeatherLoader.Transport {
        { try await self.respond($0) }
    }
}

private struct SignedIn: RelayAuthorizationProvider {
    let retriesOnUnauthorized = false
    func authorize(_ request: inout URLRequest) async throws {
        request.setValue("Bearer test", forHTTPHeaderField: "Authorization")
    }
    func didReceiveUnauthorized() async {}
}

private actor Deliveries {
    private(set) var all: [WeatherDelivery] = []
    func add(_ delivery: WeatherDelivery) { all.append(delivery) }
}

private let relay = WeatherOrigin.relay(baseUrl: "https://relay.test")
private let newark = PlanFix(ident: "KEWR", latitudeDeg: 40.6925, longitudeDeg: -74.1687)
private let solberg = PlanFix(ident: "N51", latitudeDeg: 40.5829, longitudeDeg: -74.7366)

private func query(_ origin: WeatherOrigin) -> FlightWeatherQuery {
    FlightWeatherQuery(
        origin: origin,
        points: [newark, solberg].map { [$0.latitudeDeg, $0.longitudeDeg] },
        airports: [newark, solberg].map { [$0.latitudeDeg, $0.longitudeDeg] },
        departureUnix: 1_798_034_400, arrivalUnix: 1_798_035_600, nowUnix: 1_798_034_400
    )
}

private func deliver(
    _ download: WeatherDownload, held: Set<String> = [], from answer: @escaping StubNetwork.Answer
) async throws -> (WeatherDelivery, StubNetwork) {
    let network = StubNetwork(answer)
    let deliveries = Deliveries()
    await FlightWeatherLoader(transport: network.transport, authorizer: SignedIn())
        .load([download], heldForecasts: held) { await deliveries.add($0) }
    return (try #require(await deliveries.all.first), network)
}

@Suite("Flight weather downloads")
struct FlightWeatherLoaderTests {
    private func download(_ product: PlanningProduct) throws -> WeatherDownload {
        try #require(try FlightWeatherLoader.downloads(for: query(relay)).first { $0.product == product })
    }

    @Test("Every product asks the relay first and its government source after it")
    func relayFirst() throws {
        let downloads = try FlightWeatherLoader.downloads(for: query(relay))
        #expect(Set(downloads.map(\.product)) == Set(PlanningProduct.allCases))
        for download in downloads {
            #expect(download.attempts.first?.needsSession == true)
            #expect(download.attempts.last?.needsSession == false)
        }
    }

    @Test("A relay that is down does not cost the pilot the weather")
    func fallsBack() async throws {
        let (delivery, network) = try await deliver(download(.observations)) { url in
            url.host() == "relay.test" ? (503, Data(), [:]) : (200, Data("[]".utf8), [:])
        }
        guard case let .received(receipt, _) = delivery else { Issue.record("\(delivery)"); return }
        #expect(receipt.source == "NOAA AWC")
        #expect(await network.asked.map { $0.host() } == ["relay.test", "aviationweather.gov"])
        #expect(await network.userAgents == ["FlightPlanning/1.0"])
    }

    @Test("A relay copy keeps the age and staleness the relay states")
    func age() async throws {
        let (delivery, _) = try await deliver(download(.forecasts)) { _ in
            (200, Data("[]".utf8), ["age": "600", "x-wx-stale": "1"])
        }
        guard case let .received(receipt, _) = delivery else { Issue.record("\(delivery)"); return }
        #expect(receipt.isStale)
        #expect(abs(receipt.fetchedAt.timeIntervalSinceNow + 600) < 5)
    }

    @Test("An empty advisory answer is a failure, no content is an answer")
    func emptyAdvisories() async throws {
        let (empty, _) = try await deliver(download(.sigmets)) { _ in (200, Data(), [:]) }
        guard case .failed(.sigmets, _) = empty else { Issue.record("\(empty)"); return }
        let (none, _) = try await deliver(download(.sigmets)) { _ in (204, Data(), [:]) }
        guard case .received = none else { Issue.record("\(none)"); return }
    }

    @Test("A forecast hour that is held is not downloaded again")
    func heldForecast() async throws {
        let winds = try download(.windsAloft)
        let first = try #require(winds.attempts.first)
        let (delivery, network) = try await deliver(winds, held: [first.url]) { _ in (500, Data(), [:]) }
        guard case .alreadyHeld(.windsAloft) = delivery else { Issue.record("\(delivery)"); return }
        #expect(await network.asked.isEmpty)
    }
}

@Suite("Flight weather archive")
struct FlightWeatherArchiveTests {
    @Test("Returns only what is asked for and still useful")
    func keepsWhatIsUseful() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let archive = FlightWeatherArchive(directory: folder)
        let now = Date()
        func receipt(_ url: String, hoursOld: Double) -> WeatherReceipt {
            WeatherReceipt(
                product: .observations, source: "NOAA AWC", fetchedAt: now.addingTimeInterval(-hoursOld * 3_600),
                url: url, isStale: false
            )
        }
        try archive.save(receipt("a", hoursOld: 1), Data("a".utf8))
        try archive.save(receipt("b", hoursOld: 2), Data("b".utf8))
        try archive.save(receipt("old", hoursOld: 13), Data("old".utf8))
        try archive.save(receipt("elsewhere", hoursOld: 1), Data("elsewhere".utf8))
        let loaded = archive.load(["a", "b", "old"], now: now)
        #expect(loaded.map(\.1) == [Data("b".utf8), Data("a".utf8)])
        #expect(archive.load(["elsewhere"], now: now).count == 1)
    }
}

@Suite("Weather radar")
struct WeatherRadarTests {
    @Test("The tile block covers the visible map with a bounded number of requests")
    func block() throws {
        for area in [
            MapArea(west: -75.2, south: 40.1, east: -73.4, north: 41.2),
            MapArea(west: -125, south: 24, east: -66, north: 50),
        ] {
            let block = try #require(RadarTileBlock(covering: area))
            #expect(block.area.contains(area))
            #expect(block.columns.count * block.rows.count <= 24)
            #expect(block.corners == [
                block.area.west, block.area.north, block.area.east, block.area.north,
                block.area.east, block.area.south, block.area.west, block.area.south,
            ])
        }
        #expect(RadarTileBlock(covering: MapArea(west: 170, south: 10, east: -170, north: 20)) == nil)
    }

    @Test("A view of the whole globe asks for the radar coverage, and one of Europe for nothing")
    @MainActor func coverage() throws {
        let globe = try #require(WeatherRadarModel.covered(MapArea(west: -180, south: -80, east: 100, north: 80)))
        #expect(RadarTileBlock(covering: globe) != nil)
        let route = MapArea(west: -75.2, south: 40.1, east: -73.4, north: 41.2)
        #expect(WeatherRadarModel.covered(route) == route)
        #expect(WeatherRadarModel.covered(MapArea(west: 5, south: 45, east: 12, north: 52)) == nil)
    }

    @Test("The loop ends with the newest frame and covers an hour")
    @MainActor func loop() {
        let minute: Int64 = 60_000
        let newest: Int64 = 1_798_034_400_000
        let listed = (0..<60).map { newest - Int64($0) * 2 * minute }.shuffled()
        let frames = WeatherRadarModel.loop(of: listed)
        #expect(frames.last == newest)
        #expect(frames == frames.sorted())
        #expect((6...7).contains(frames.count))
        #expect(newest - (frames.first ?? 0) >= 50 * minute)
        #expect(WeatherRadarModel.loop(of: []).isEmpty)
    }

    @Test("Missing tiles make the image partial, and no tiles make no image")
    func partial() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let block = try #require(RadarTileBlock(covering: MapArea(west: -76, south: 39, east: -73, north: 42)))
        let tile = try Self.tile()
        func image(_ answer: @escaping StubNetwork.Answer) async -> RadarImage? {
            await RadarImageBuilder(directory: folder, transport: StubNetwork(answer).transport)
                .image(validUnixMs: 1_798_034_400_000, block: block, origin: .government, authorizer: nil)
        }
        let whole = try #require(await image { _ in (200, tile, [:]) })
        #expect(!whole.isPartial)
        let source = try #require(CGImageSourceCreateWithURL(whole.fileUrl as CFURL, nil))
        let joined = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
        #expect(joined.width == block.columns.count * 256)
        #expect(joined.height == block.rows.count * 256)
        let edge = try PlanningBridge.radarTileRequest(
            .government, validUnixMs: 1_798_034_400_000, z: block.zoom, x: block.columns.lowerBound,
            y: block.rows.lowerBound
        ).url
        let part = try #require(await image { $0.absoluteString == edge ? (500, Data(), [:]) : (200, tile, [:]) })
        #expect(part.isPartial)
        #expect(await image { _ in (500, Data(), [:]) } == nil)
    }

    private static func tile() throws -> Data {
        let context = try #require(CGContext(
            data: nil, width: 256, height: 256, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        let data = NSMutableData()
        let png = try #require(CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(png, try #require(context.makeImage()), nil)
        #expect(CGImageDestinationFinalize(png))
        return data as Data
    }
}

@Suite("Flight planning model", .timeLimit(.minutes(1)))
@MainActor
struct FlightPlanningModelTests {
    private let request = PlanRequest(
        fixes: [newark, solberg], departureElevationFt: 17, destinationElevationFt: 195,
        cruiseAltitudeFt: 2_500, departureUnix: nil, rules: .vfr, cruiseTasKt: 110, cruiseBurnGph: 9,
        fuelOnBoardGal: 30, alternate: nil, corridorWidthNm: PlanCorridor.standardWidthNm
    )

    private nonisolated static func metar() -> Data {
        Data("""
        [{"icaoId":"KEWR","obsTime":\(Int(Date().timeIntervalSince1970) - 600),"lat":40.683,"lon":-74.169,
        "rawOb":"METAR KEWR 231353Z 31014KT 10SM BKN040","visib":"10+","wdir":310,"wspd":14,
        "clouds":[{"cover":"BKN","base":4000}]}]
        """.utf8)
    }

    private func model(_ answer: @escaping StubNetwork.Answer) -> FlightPlanningModel {
        FlightPlanningModel(
            session: FfiSessionHandle(ptr: flightdeck_session_new_on(CelestialBody.earthWgs84Egm96.rawValue)), archive: nil,
            transport: StubNetwork(answer).transport, terrain: RouteTerrain { _ in nil }
        )
    }

    /// Waits for the model to change until it is as expected, or until the time limit cancels.
    private func settle(until done: @escaping @MainActor () -> Bool) async {
        while !done(), !Task.isCancelled {
            let changes = AsyncStream<Void> { changed in
                withObservationTracking { _ = done() } onChange: { changed.finish() }
            }
            for await _ in changes {}
        }
    }

    @Test("A plan is evaluated without weather and again when weather arrives")
    func evaluates() async throws {
        let model = model { url in
            url.path().hasSuffix("/metar") ? (200, Self.metar(), [:]) : (503, Data(), [:])
        }
        model.update([.active: request], origin: .government, authorizer: nil)
        await settle { model.evaluations[.active]?.departure.observed != nil && !model.isLoadingWeather }
        let evaluation = try #require(model.evaluations[.active])
        #expect(evaluation.departure.observed?.station == "KEWR")
        #expect(evaluation.log.windCoverage == .none)
        #expect(evaluation.log.fuel.landingGal != nil)
        #expect(model.status(of: .observations).failure == nil)
        #expect(model.status(of: .sigmets).failure != nil)
        #expect(model.status(of: .sigmets).receipt == nil)
    }

    @Test("A product of which one part is missing does not look complete")
    func partialProduct() async throws {
        let model = model { url in
            // The two rows around Newark and Solberg are 40-41 and 41-42 degrees north.
            url.path().hasSuffix("/metar") && url.query()?.contains("bbox=40,") == true
                ? (200, Self.metar(), [:]) : (503, Data(), [:])
        }
        model.update([.active: request], origin: .government, authorizer: nil)
        await settle { model.status(of: .observations).receipt != nil && !model.isLoadingWeather }
        #expect(model.status(of: .observations).failure != nil)
    }

    @Test("A route that is removed leaves nothing behind")
    func removed() async {
        let model = model { _ in (503, Data(), [:]) }
        model.update([.active: request], origin: .government, authorizer: nil)
        await settle { model.evaluations[.active] != nil }
        model.update([:], origin: .government, authorizer: nil)
        #expect(model.evaluations.isEmpty)
        #expect(model.terrain.isEmpty)
    }

    @Test("Weather of another route does not count, and what is missing is named")
    func holdings() async throws {
        let isConnected = OSAllocatedUnfairLock(initialState: true)
        let model = model { url in
            let isAnswered = url.path().hasSuffix("/metar") && isConnected.withLock { $0 }
            return isAnswered ? (200, Self.metar(), [:]) : (503, Data(), [:])
        }
        #expect(model.holdings == WeatherHoldings(asOf: nil, missing: PlanningProduct.allCases))
        let started = Date()
        model.update([.active: request], origin: .government, authorizer: nil)
        await settle { model.status(of: .observations).receipt != nil && !model.isLoadingWeather }
        let age = try #require(model.holdings.asOf).timeIntervalSince(started)
        #expect(age >= 0 && age < 60)
        #expect(model.holdings.missing == PlanningProduct.allCases.filter { $0 != .observations })

        let elsewhere = PlanRequest(
            fixes: [newark, PlanFix(ident: "KLAX", latitudeDeg: 33.94, longitudeDeg: -118.41)], departureElevationFt: 17,
            destinationElevationFt: 128, cruiseAltitudeFt: 2_500, departureUnix: nil, rules: .vfr, cruiseTasKt: 110,
            cruiseBurnGph: 9, fuelOnBoardGal: 30, alternate: nil, corridorWidthNm: PlanCorridor.standardWidthNm
        )
        isConnected.withLock { $0 = false }
        model.update([.active: elsewhere], origin: .government, authorizer: nil)
        await settle { model.status(of: .observations).failure != nil && !model.isLoadingWeather }
        #expect(model.status(of: .observations).receipt != nil, "the last answer is still there, for the other route")
        #expect(model.holdings == WeatherHoldings(asOf: nil, missing: PlanningProduct.allCases))
    }

    @Test("The plan is checked against airspace without the pilot having looked at any")
    func airspaceIsLoaded() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory) }
        let store = AeroDataPackStore(storeDirectory: directory.appendingPathComponent("packs"))
        let pack = try #require(store.installedPacks.first { $0.authority == .faaNasrAirspace })
        store.setReferenceUtcOverride(pack.effectiveFromUtc.addingTimeInterval(60))
        let controller = FlightDeckController(
            body: .earthWgs84Egm96, dataPackStore: store, fplStoreBaseDir: directory.appendingPathComponent("plans").path
        )
        #expect(controller.planRequests[.active]?.airspaceFile == pack.filePath)
        controller.planning = FlightPlanningModel(
            session: controller.sessionHandle, archive: nil,
            transport: StubNetwork { _ in (503, Data(), [:]) }.transport, terrain: RouteTerrain { _ in nil }
        )
        controller.evaluatePlans(origin: .government, authorizer: nil)
        await settle { controller.planEvaluation() != nil }
        let evaluation = try #require(controller.planEvaluation())
        #expect(evaluation.profile.airspaceCharted)
        #expect(evaluation.profile.airspaces.filter { $0.classCode == "B" }.count == 1)
        for airspace in evaluation.profile.airspaces {
            #expect(!airspace.shelves.isEmpty)
            for shelf in airspace.shelves {
                let there = controller.airspacesAtPoint(latitudeDeg: shelf.latitudeDeg, longitudeDeg: shelf.longitudeDeg)
                #expect(
                    there.contains {
                        $0.airspaceKey == airspace.airspaceKey && $0.altitudeSummary == shelf.altitudeSummary
                    },
                    "The profile and the map disagree about \(airspace.name), \(shelf.altitudeSummary)"
                )
            }
        }
    }

    @Test("A leg on its way to a spot warns only of airspace the plan would warn of")
    func spotIsGradedLikeThePlan() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: directory) }
        let store = AeroDataPackStore(storeDirectory: directory)
        let pack = try #require(store.installedPacks.first { $0.authority == .faaNasrAirspace })
        store.setReferenceUtcOverride(pack.effectiveFromUtc.addingTimeInterval(60))
        let controller = FlightDeckController(body: .earthWgs84Egm96, dataPackStore: store)
        // Center sectors lie over open country, as over every place.
        #expect(!controller.airspacesAtPoint(latitudeDeg: 39.0, longitudeDeg: -116.3).isEmpty)
        #expect(controller.spotAirspace(latitudeDeg: 39.0, longitudeDeg: -116.3) == nil)
        #expect(controller.spotAirspace(latitudeDeg: 40.6925, longitudeDeg: -74.1687)?.severity == .note)
        let restricted = try #require(controller.spotAirspace(latitudeDeg: 37.2, longitudeDeg: -116.2))
        #expect(restricted.severity == .caution)
        #expect(restricted.name.hasPrefix("R-") && !restricted.altitudeSummary.isEmpty)
    }
}
