import Foundation
import Observation

/// What is planned in one slot, before weather and terrain are added.
public struct PlanRequest: Equatable, Sendable {
    public var fixes: [PlanFix]
    public var departureElevationFt: Double
    public var destinationElevationFt: Double
    public var cruiseAltitudeFt: Double
    /// `nil` while the pilot has not set a time.
    public var departureUnix: Int64?
    public var rules: PlanInput.Rules
    public var cruiseTasKt: Double
    public var cruiseBurnGph: Double
    public var fuelOnBoardGal: Double?
    public var alternate: PlanFix?
    /// Where airspace along the route is read from. Part of the request, so that a downloaded file
    /// has the plan checked again.
    public var airspaceFile: String?

    /// Above this altitude the crew needs oxygen after 30 minutes (14 CFR 91.211), so higher
    /// altitudes are compared only when the plan is already there.
    static let oxygenAltitudeFt = 12_500.0

    /// The planned time, or now when none is set or it has passed.
    func departure(now: Date) -> Int64 {
        max(departureUnix ?? 0, Int64(now.timeIntervalSince1970))
    }

    func input(terrain: [PlanTerrainSample], now: Date) -> PlanInput {
        PlanInput(
            fixes: fixes,
            departureElevationFt: departureElevationFt,
            destinationElevationFt: destinationElevationFt,
            cruiseAltitudeFt: cruiseAltitudeFt,
            ceilingFt: max(cruiseAltitudeFt, Self.oxygenAltitudeFt),
            departureUnix: departure(now: now),
            nowUnix: Int64(now.timeIntervalSince1970),
            rules: rules,
            cruiseTasKt: cruiseTasKt,
            cruiseBurnGph: cruiseBurnGph,
            fuelOnBoardGal: fuelOnBoardGal,
            alternate: alternate,
            terrain: terrain
        )
    }
}

/// How one weather product stands.
public struct WeatherProductStatus: Equatable, Sendable, Identifiable {
    public let product: PlanningProduct
    /// Last copy received, kept when a later request fails.
    public internal(set) var receipt: WeatherReceipt?
    /// Why the last request failed; `nil` after a success.
    public internal(set) var failure: String?
    public var id: PlanningProduct { product }
}

/// Evaluates the planned routes against weather, terrain and airspace whenever one of them changes.
///
/// Every screen reads the same ``evaluations``, so trip times and fuel agree everywhere.
@MainActor
@Observable
public final class FlightPlanningModel {
    /// Result per slot. A slot without a flyable route has none.
    public private(set) var evaluations: [PlanSlotId: PlanEvaluation] = [:]
    /// Why a slot cannot be evaluated, in words for the pilot.
    public private(set) var problems: [PlanSlotId: String] = [:]
    public private(set) var weather: [WeatherProductStatus] = PlanningProduct.allCases.map {
        WeatherProductStatus(product: $0)
    }
    public private(set) var isLoadingWeather = false
    /// Ground along each slot's route.
    public private(set) var terrain: [PlanSlotId: [PlanTerrainSample]] = [:]
    /// Changes when new weather was read, for drawings made from it.
    public private(set) var weatherRevision: UInt64 = 0

    /// Older weather is asked for again while a plan is open.
    static let weatherMaxAge: TimeInterval = 10 * 60

    /// Called with every result for the active route.
    @ObservationIgnored var onActiveEvaluation: ((PlanEvaluation) -> Void)?

    @ObservationIgnored private let session: FfiSessionHandle
    @ObservationIgnored private let archive: FlightWeatherArchive?
    @ObservationIgnored private let transport: FlightWeatherLoader.Transport
    @ObservationIgnored private let terrainReader: RouteTerrain
    @ObservationIgnored private var requests: [PlanSlotId: PlanRequest] = [:]
    @ObservationIgnored private var terrainRoutes: [PlanSlotId: [PlanFix]] = [:]
    /// What the core holds for the present routes: address and time asked.
    @ObservationIgnored private var held: [String: Date] = [:]
    /// Products of which some part is missing from the present download. The parts that did arrive
    /// must not make the product look complete.
    @ObservationIgnored private var failedParts: Set<PlanningProduct> = []
    @ObservationIgnored private var weatherKey: WeatherKey?
    @ObservationIgnored private var weatherAskedAt: Date = .distantPast
    @ObservationIgnored private var weatherTask: Task<Void, Never>?
    @ObservationIgnored private var evaluationTask: Task<Void, Never>?
    @ObservationIgnored private var evaluationIsStale = false

    /// What decides which weather to download.
    private struct WeatherKey: Equatable {
        let origin: WeatherOrigin
        let points: [[Double]]
        let departureHour: Int64
        let arrivalHour: Int64
    }

    init(
        session: FfiSessionHandle,
        archive: FlightWeatherArchive? = .standard(),
        transport: @escaping FlightWeatherLoader.Transport = FlightWeatherLoader.live,
        terrain: RouteTerrain = RouteTerrain { await AeroChartTileProxy.shared.terrainTileData($0) }
    ) {
        self.session = session
        self.archive = archive
        self.transport = transport
        self.terrainReader = terrain
    }

    public func status(of product: PlanningProduct) -> WeatherProductStatus {
        weather.first { $0.product == product } ?? WeatherProductStatus(product: product)
    }

    /// Takes the routes as they are now and brings everything derived from them up to date.
    func update(
        _ requests: [PlanSlotId: PlanRequest],
        origin: WeatherOrigin,
        authorizer: (any RelayAuthorizationProvider)?,
        forceWeather: Bool = false
    ) {
        self.requests = requests
        evaluations = evaluations.filter { requests[$0.key] != nil }
        problems = problems.filter { requests[$0.key] != nil }
        terrain = terrain.filter { requests[$0.key] != nil }
        terrainRoutes = terrainRoutes.filter { requests[$0.key] != nil }
        guard !requests.isEmpty else {
            weatherTask?.cancel()
            weatherKey = nil
            return
        }
        for (slot, request) in requests { loadTerrain(for: slot, along: request.fixes) }
        evaluate()
        loadWeather(origin: origin, authorizer: authorizer, force: forceWeather)
    }

    // MARK: - Evaluation

    /// Evaluates every slot off the main thread. Requests during a run cause one more run.
    private func evaluate() {
        evaluationIsStale = true
        guard evaluationTask == nil else { return }
        evaluationTask = Task { [weak self] in
            while let self, self.evaluationIsStale {
                self.evaluationIsStale = false
                let now = Date()
                let inputs = self.requests.map { slot, request in
                    (slot, request.input(terrain: self.terrain[slot] ?? [], now: now))
                }
                let session = self.session
                let results = await Task.detached(priority: .userInitiated) {
                    inputs.map { slot, input in (slot, Result { try PlanningBridge.evaluate(input, in: session) }) }
                }.value
                for (slot, result) in results where self.requests[slot] != nil { self.publish(result, for: slot) }
            }
            self?.evaluationTask = nil
        }
    }

    private func publish(_ result: Result<PlanEvaluation, any Error>, for slot: PlanSlotId) {
        switch result {
        case let .success(evaluation):
            if evaluations[slot] != evaluation { evaluations[slot] = evaluation }
            problems[slot] = nil
            if slot == .active { onActiveEvaluation?(evaluation) }
        case let .failure(error):
            evaluations[slot] = nil
            problems[slot] = error.localizedDescription
        }
    }

    // MARK: - Terrain

    /// Spacing of terrain points, coarser on long routes.
    private static func terrainPoints(along fixes: [PlanFix]) -> [RouteTerrain.Point] {
        var legs: [(from: PlanFix, to: PlanFix, lengthNm: Double)] = []
        for (from, to) in zip(fixes, fixes.dropFirst()) {
            legs.append((from, to, RouteLegMetrics.between(
                lat1Deg: from.latitudeDeg, lon1Deg: from.longitudeDeg,
                lat2Deg: to.latitudeDeg, lon2Deg: to.longitudeDeg,
                radiusMeters: 6_371_008.8
            ).distanceNauticalMiles))
        }
        let total = legs.map(\.lengthNm).reduce(0, +)
        guard total > 0.1 else { return [] }
        let spacing = max(total / 400, 0.25)
        var points: [RouteTerrain.Point] = []
        var start = 0.0
        for leg in legs where leg.lengthNm > 0 {
            for step in 0..<max(Int((leg.lengthNm / spacing).rounded(.up)), 1) {
                let part = min(Double(step) * spacing / leg.lengthNm, 1)
                points.append(Self.point(on: leg, part: part, startNm: start))
            }
            start += leg.lengthNm
        }
        if let last = legs.last(where: { $0.lengthNm > 0 }) {
            points.append(Self.point(on: last, part: 1, startNm: start - last.lengthNm))
        }
        return points
    }

    /// Straight in latitude and longitude, which stays within the corridor on legs of a few
    /// hundred miles.
    private static func point(
        on leg: (from: PlanFix, to: PlanFix, lengthNm: Double), part: Double, startNm: Double
    ) -> RouteTerrain.Point {
        RouteTerrain.Point(
            distanceNm: startNm + leg.lengthNm * part,
            latitudeDeg: leg.from.latitudeDeg + (leg.to.latitudeDeg - leg.from.latitudeDeg) * part,
            longitudeDeg: leg.from.longitudeDeg + (leg.to.longitudeDeg - leg.from.longitudeDeg) * part
        )
    }

    private func loadTerrain(for slot: PlanSlotId, along fixes: [PlanFix]) {
        guard terrainRoutes[slot] != fixes else { return }
        terrainRoutes[slot] = fixes
        terrain[slot] = nil
        let points = Self.terrainPoints(along: fixes)
        let reader = terrainReader
        Task { [weak self] in
            let samples = await Task.detached(priority: .utility) { await reader.highest(along: points) }.value
            guard let self, self.terrainRoutes[slot] == fixes else { return }
            self.terrain[slot] = samples
            // Without tiles there is no terrain; the next change of anything asks again.
            if samples.isEmpty { self.terrainRoutes[slot] = nil } else { self.evaluate() }
        }
    }

    // MARK: - Weather

    private func loadWeather(origin: WeatherOrigin, authorizer: (any RelayAuthorizationProvider)?, force: Bool) {
        let now = Date()
        let query = weatherQuery(origin: origin, now: now)
        let key = WeatherKey(
            origin: origin, points: query.points,
            departureHour: query.departureUnix / 3_600, arrivalHour: query.arrivalUnix / 3_600
        )
        guard force || key != weatherKey || now.timeIntervalSince(weatherAskedAt) > Self.weatherMaxAge else { return }
        let isMove = weatherKey != nil && key != weatherKey
        weatherKey = key
        weatherAskedAt = now
        weatherTask?.cancel()
        isLoadingWeather = true
        weatherTask = Task { [weak self] in
            // The pilot may still be entering the route.
            if isMove, !force { try? await Task.sleep(for: .milliseconds(700)) }
            guard let self, !Task.isCancelled else { return }
            await self.download(query, authorizer: authorizer)
            if !Task.isCancelled { self.isLoadingWeather = false }
        }
    }

    private func download(_ query: FlightWeatherQuery, authorizer: (any RelayAuthorizationProvider)?) async {
        guard let downloads = try? FlightWeatherLoader.downloads(for: query), !downloads.isEmpty else {
            for product in PlanningProduct.allCases {
                set(product) { $0.failure = "The route is too long for one weather request." }
            }
            return
        }
        let addresses = Set(downloads.flatMap(\.attempts).map(\.url))
        // Weather of another area replaces this area's in the core, so it no longer counts as held.
        held = held.filter { addresses.contains($0.key) }
        await readArchive(addresses)
        failedParts = []
        let loader = FlightWeatherLoader(transport: transport, authorizer: authorizer)
        await loader.load(downloads, heldForecasts: Set(held.keys)) { [weak self] in await self?.receive($0) }
    }

    private func weatherQuery(origin: WeatherOrigin, now: Date) -> FlightWeatherQuery {
        var points: [[Double]] = []
        var airports: [[Double]] = []
        var departure = Int64.max
        var arrival = Int64.min
        for request in requests.sorted(by: { $0.key.rawValue < $1.key.rawValue }).map(\.value) {
            let leaves = request.departure(now: now)
            // Half as long again covers a strong headwind without waiting for the winds to know it.
            let flightTime = Int64(Self.stillAirSeconds(request) * 1.5)
            departure = min(departure, leaves)
            arrival = max(arrival, leaves + flightTime)
            let ends = [request.fixes.first, request.fixes.last, request.alternate].compactMap { $0 }
            airports += ends.map { [$0.latitudeDeg, $0.longitudeDeg] }
            points += (request.fixes + ends).map { [$0.latitudeDeg, $0.longitudeDeg] }
        }
        return FlightWeatherQuery(
            origin: origin, points: points, airports: airports, departureUnix: departure, arrivalUnix: arrival,
            nowUnix: Int64(now.timeIntervalSince1970)
        )
    }

    private static func stillAirSeconds(_ request: PlanRequest) -> Double {
        let miles = terrainPoints(along: request.fixes).last?.distanceNm ?? 0
        return miles / max(request.cruiseTasKt, 30) * 3_600
    }

    private func receive(_ delivery: WeatherDelivery) async {
        switch delivery {
        case let .received(receipt, data):
            await read(receipt, data)
            if let archive {
                Task.detached(priority: .utility) {
                    do { try archive.save(receipt, data) } catch { NSLog("[weather] not kept offline: %@", "\(error)") }
                }
            }
        case .alreadyHeld:
            break
        case let .failed(product, reason):
            failedParts.insert(product)
            set(product) { $0.failure = reason }
        }
    }

    /// Hands one product to the core and evaluates again.
    private func read(_ receipt: WeatherReceipt, _ data: Data) async {
        let session = session
        let result = await Task.detached(priority: .userInitiated) {
            Result { try PlanningBridge.ingest(receipt.product, data, into: session) }
        }.value
        switch result {
        case .success:
            held[receipt.url] = receipt.fetchedAt
            set(receipt.product) {
                $0.receipt = receipt
                if !failedParts.contains(receipt.product) { $0.failure = nil }
            }
            weatherRevision &+= 1
            evaluate()
        case let .failure(error):
            failedParts.insert(receipt.product)
            set(receipt.product) { $0.failure = error.localizedDescription }
        }
    }

    /// Reads offline copies of what is about to be asked for, where the core has nothing as recent.
    private func readArchive(_ addresses: Set<String>) async {
        guard let archive else { return }
        for (receipt, data) in await Task.detached(operation: { archive.load(addresses) }).value
        where !Task.isCancelled && receipt.fetchedAt > held[receipt.url] ?? .distantPast {
            await read(receipt, data)
        }
    }

    private func set(_ product: PlanningProduct, _ change: (inout WeatherProductStatus) -> Void) {
        guard let index = weather.firstIndex(where: { $0.product == product }) else { return }
        change(&weather[index])
    }

    /// Wind barbs for the visible map, or `nil` when no forecast is held.
    public func windBarbs(_ query: WindBarbQuery) async -> String? {
        let session = session
        return await Task.detached(priority: .userInitiated) {
            try? PlanningBridge.windBarbs(query, in: session)
        }.value
    }
}
