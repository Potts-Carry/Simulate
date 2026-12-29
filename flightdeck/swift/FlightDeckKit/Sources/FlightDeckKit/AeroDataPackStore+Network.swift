import Foundation

/// What the store fetches by itself, and over which connection.
extension AeroDataPackStore {
    /// How long a list of published editions is good for before it is fetched again.
    private static let listLifetime: TimeInterval = 6 * 3600

    /// Keeps every subscription up to date for as long as it runs: once now, and again whenever
    /// the connection changes. Over a metered connection it only looks what there is to fetch.
    public func keepUpToDate(over connections: AsyncStream<AeroNetwork> = AeroNetwork.changes()) async {
        for await connection in connections where connection.isReachable {
            let isListed = lastCatalogCheckUtc.map { Date().timeIntervalSince($0) < Self.listLifetime } ?? false
            if !isListed {
                await refreshRemoteCatalog(primaryUrl: listUrls.primary, fallbackUrl: listUrls.fallback)
            }
            fetchWhatIsDue(isMetered: connection.isMetered)
        }
    }

    private func fetchWhatIsDue(isMetered: Bool) {
        let now = effectiveReferenceUtc
        let products = updatableProducts.filter { isSyncDue(for: $0, at: now) }
        let sheets = subscribedSheetsMissing()
        guard !isMetered else {
            isWaitingForWiFi = products.contains { !isUnderWay(.product($0)) }
                || sheets.contains { !isUnderWay(.sheet($0.key)) }
            return
        }
        isWaitingForWiFi = false
        enqueueProductSync(products)
        startSheetQueue(for: sheets)
    }

    private func isUnderWay(_ item: AeroDownloadItem) -> Bool {
        activity.phase(of: item)?.isActive ?? false
    }

    /// Subscribed products to look after. Plates come as volumes once one of those is here.
    var updatableProducts: Set<AeroDataAuthority> {
        let comeAsVolumes = !listedSheetIds(in: .dtppVolumes).isEmpty && !installedDtppVolumePaths().isEmpty
        return comeAsVolumes ? subscriptions.products.subtracting([.faaDtpp]) : subscriptions.products
    }

    /// Why `item` is transferred.
    func cause(of item: AeroDownloadItem) -> AeroTransferCause {
        askedDownloads.contains(item) ? .asked : .automatic
    }

    /// Takes note that the pilot wants `items` now, also those that are in the queue already.
    func ask(for items: some Sequence<AeroDownloadItem>) {
        askedDownloads.formUnion(items)
        isWaitingForWiFi = false
    }

    /// Takes `item` out of the queue, to be fetched when a connection comes that costs nothing.
    func holdBack(_ item: AeroDownloadItem, entryId: String) {
        activity[item] = nil
        activity.cancelEntry(id: entryId)
        isWaitingForWiFi = true
    }
}
