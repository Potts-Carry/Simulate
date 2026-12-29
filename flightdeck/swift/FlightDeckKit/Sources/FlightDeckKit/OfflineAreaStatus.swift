import Foundation

/// How one entry of the pilot's list of areas stands on the device.
public struct OfflineAreaStatus: Equatable, Sendable {
    public enum State: Equatable, Sendable {
        /// Its time is over.
        case ended
        /// The lists of published files are not here, so nobody can say.
        case unknown
        /// Its files wait or are on their way: bytes that are here, and bytes of all of them.
        case running(done: Int64, total: Int64)
        case failed(String)
        /// Something is not here, and nothing is under way.
        case missing
        case complete
    }

    public let state: State
    /// Size of its files, without the terrain that is cut out for it.
    public let bytes: Int64
    public let missingBytes: Int64
    /// Products that somebody publishes there.
    public let available: [OfflineProduct]
    /// Products that nobody publishes there.
    public let unavailable: [OfflineProduct]
}

/// What an area costs that is not in the list yet.
public struct OfflineAreaCost: Equatable, Sendable {
    /// How much has to be fetched.
    public let bytes: Int64
    /// Products that nobody publishes there.
    public let unavailable: [OfflineProduct]
    /// Space on the device, when the system says so and it is too little.
    public let roomThatIsTooLittle: Int64?
}

extension AeroDataPackStore {
    /// How `area` stands. Asks for nothing from outside.
    public func status(of area: OfflineArea) -> OfflineAreaStatus {
        let report = offlinePlan.areas.first { $0.id == area.id }
        let products = report?.products ?? []
        let available = products.filter { !$0.keys.isEmpty }.map(\.product)
        return OfflineAreaStatus(
            state: state(of: area, report), bytes: report?.bytes ?? 0, missingBytes: report?.missingBytes ?? 0,
            available: available, unavailable: products.map(\.product).filter { !available.contains($0) }
        )
    }

    private func state(of area: OfflineArea, _ report: OfflinePlan.Area?) -> OfflineAreaStatus.State {
        guard let report, report.known else { return .unknown }
        guard !report.ended else { return .ended }
        let items = items(of: area)
        if let running = progress(
            of: items, bytes: report.bytes, missingBytes: report.missingBytes, isMakingTerrain: isTerrainUnderWay(for: area)
        ) { return running }
        guard hasPublishedLists else { return .unknown }
        let isTerrainMissing = report.products.contains { $0.product == .terrain && !$0.keys.isEmpty }
            && !hasTerrain(of: area)
        return report.missingBytes > 0 || isTerrainMissing ? .missing : .complete
    }

    /// How far the downloads of `items` are, or how one of them failed. `nil` when none is under way.
    private func progress(
        of items: Set<AeroDownloadItem>, bytes: Int64, missingBytes: Int64, isMakingTerrain: Bool
    ) -> OfflineAreaStatus.State? {
        let entries = activity.queueEntries.filter { items.contains($0.item) }
        if !entries.isEmpty || isMakingTerrain {
            let terrain = entries.first { $0.item == .areaTerrain }?.totalBytes ?? 0
            let total = bytes + terrain
            let left = missingBytes + terrain - entries.reduce(0) { $0 + $1.completedBytes }
            return .running(done: min(max(total - left, 0), total), total: total)
        }
        for item in items {
            if case .failed(let reason) = activity.phase(of: item) { return .failed(reason) }
        }
        return nil
    }

    /// How far `product` is for `area`, or how it failed; `nil` when nothing of it is under way.
    public func progress(of product: OfflineProduct, for area: OfflineArea) -> OfflineAreaStatus.State? {
        let report = offlinePlan.areas.first { $0.id == area.id }?.products.first { $0.product == product }
        return progress(
            of: items(of: area, only: product), bytes: report?.bytes ?? 0, missingBytes: report?.missingBytes ?? 0,
            isMakingTerrain: product == .terrain && isTerrainUnderWay(for: area)
        )
    }

    /// Whether the lists of published files are here, from today or an earlier day.
    public var hasPublishedLists: Bool { !availableRemoteEntries.isEmpty || !listedSheetIds(in: .sectional).isEmpty }

    private func isTerrainUnderWay(for area: OfflineArea) -> Bool {
        areaTerrainUnderWay?.places.contains(area.place) == true
            && activity.phase(of: .areaTerrain)?.isActive == true
    }

    /// What has to be on the device for `area`, of all products or only of `product`.
    public func items(of area: OfflineArea, only product: OfflineProduct? = nil) -> Set<AeroDownloadItem> {
        let files = offlinePlan.files.filter { $0.areas.contains(area.id) && (product == nil || $0.product == product) }
        let isCut = files.contains { $0.product == .terrain && !$0.whole }
        return Set(files.filter(\.whole).compactMap { AeroDownloadItem(key: $0.key) }).union(isCut ? [.areaTerrain] : [])
    }

    /// Stops the downloads for `area`, of all products or only of `product`.
    public func stopFetching(for area: OfflineArea, only product: OfflineProduct? = nil) {
        let items = items(of: area, only: product)
        for entry in activity.queueEntries where items.contains(entry.item) { stopDownload(entry) }
        if items.contains(.areaTerrain) { stopAreaTerrain() }
    }

    /// Size of the terrain that was cut out for `area`, or `nil` when there is none.
    public func terrainBytes(of area: OfflineArea) async -> Int64? {
        guard let archive = areaTerrain, archive.contents.places.contains(area.place) else { return nil }
        return try? await archive.bytes(of: area.place)
    }

    /// What it costs to add `area` to the list. The terrain of all areas is one file, so this counts
    /// also what another area still lacks of it.
    public func cost(of area: OfflineArea) async throws -> OfflineAreaCost {
        var then = subscriptions.offline
        then.areas.removeAll { $0.id == area.id }
        then.areas.append(area)
        let report = offlinePlan(for: then).areas.first { $0.id == area.id }
        let bytes = try await (report?.missingBytes ?? 0) + terrainToFetch(for: then)
        let room = freeSpace.flatMap { $0 < bytes ? $0 : nil }
        return OfflineAreaCost(
            bytes: bytes, unavailable: report?.products.filter(\.keys.isEmpty).map(\.product) ?? [],
            roomThatIsTooLittle: room
        )
    }

    /// Whether an area is the only reason for `item` to be on the device.
    public func isForAreasOnly(_ item: AeroDownloadItem) -> Bool {
        isWanted(item) && !subscriptions.contains(item)
    }

    /// Bytes that downloads can still take, when the system says so.
    public var freeSpace: Int64? { freeRoom().map { max($0 - Self.spareRoom, 0) } }

    // MARK: Products

    /// Files of `product` that the pilot chose one by one.
    public func ownFiles(of product: OfflineProduct) -> Set<AeroDownloadItem> {
        let sheets = Self.areaSets.filter { $0.1 == product }.flatMap { set, _ in
            subscriptions.sheets.filter(set.ownsKey).map(AeroDownloadItem.sheet)
        }
        let products = Self.areaProducts.filter { $0.1 == product && subscriptions.products.contains($0.0) }
        return Set(sheets + products.map { .product($0.0) })
    }

    /// Space that `product` takes, whatever it was downloaded for.
    public func bytesHere(of product: OfflineProduct) -> Int64 {
        let sheets = Self.areaSets.filter { $0.1 == product }
            .flatMap { currentSheets(of: $0.0) + upcomingSheets(of: $0.0) }
            .filter(isSheetInstalled).reduce(Int64(0)) { $0 + $1.bytes }
        let authorities = Set(Self.areaProducts.filter { $0.1 == product }.map(\.0))
        let packs = installedPacks.filter { authorities.contains($0.authority) && !$0.isBundledSeed }
        return sheets + packs.reduce(0) { $0 + $1.sizeBytes } + (product == .terrain ? areaTerrainBytes : 0)
    }

    /// Keeps `product` no longer, for any area or by itself, and deletes what is here of it.
    public func stopKeeping(_ product: OfflineProduct) {
        let own = ownFiles(of: product)
        var choice = subscriptions.offline
        choice.products.remove(product)
        keep(choice)
        for (set, _) in Self.areaSets where set.ownsAny(of: own) {
            removeSheets(ids: own.compactMap { set.memberId(of: $0) }, in: set)
        }
        for case .product(let authority) in own { removeProductBundle([authority]) }
    }
}

private extension ChartSet {
    func memberId(of item: AeroDownloadItem) -> String? {
        guard case .sheet(let key) = item, ownsKey(key) else { return nil }
        return memberId(ofKey: key)
    }

    func ownsAny(of items: Set<AeroDownloadItem>) -> Bool { items.contains { memberId(of: $0) != nil } }
}
