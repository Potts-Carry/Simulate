import Foundation

/// What the store fetches by itself, and over which connection.
extension AeroDataPackStore {
    /// How long a list of published editions is good for before it is fetched again.
    private static let listLifetime: TimeInterval = 6 * 3600

    /// Keeps everything that is wanted up to date for as long as it runs: once now, and again
    /// whenever the connection changes. Over a metered connection it only looks what there is to
    /// fetch.
    public func keepUpToDate(over connections: AsyncStream<AeroNetwork> = AeroNetwork.changes()) async {
        for await connection in connections {
            self.connection = connection
            guard connection.isReachable else { continue }
            let isListed = lastCatalogCheckUtc.map { Date().timeIntervalSince($0) < Self.listLifetime } ?? false
            if !isListed {
                await refreshRemoteCatalog(primaryUrl: listUrls.primary, fallbackUrl: listUrls.fallback)
            }
            removeWhatNothingAsksFor()
            fetchWhatIsDue(isMetered: connection.isMetered)
        }
    }

    func fetchWhatIsDue(isMetered: Bool) {
        let now = effectiveReferenceUtc
        let products = updatableProducts.filter { isSyncDue(for: $0, at: now) && !stoppedDownloads.contains(.product($0)) }
        let sheets = wantedSheetsMissing().filter { !stoppedDownloads.contains(.sheet($0.key)) }
        guard !isMetered else {
            isWaitingForWiFi = products.contains { !isUnderWay(.product($0)) }
                || sheets.contains { !isUnderWay(.sheet($0.key)) }
                || (isAreaTerrainMissing && !isUnderWay(.areaTerrain) && !stoppedDownloads.contains(.areaTerrain))
            fetchAreaTerrain(isLocalOnly: true)
            return
        }
        isWaitingForWiFi = false
        enqueueProductSync(products)
        startSheetQueue(for: sheets)
        fetchAreaTerrain()
    }

    private func isUnderWay(_ item: AeroDownloadItem) -> Bool {
        activity.phase(of: item)?.isActive ?? false
    }

    /// Products to look after. Plates come as volumes once one of those is here.
    var updatableProducts: Set<AeroDataAuthority> {
        let comeAsVolumes = !listedSheetIds(in: .dtppVolumes).isEmpty && !installedDtppVolumePaths().isEmpty
        return comeAsVolumes ? wantedProducts.subtracting([.faaDtpp]) : wantedProducts
    }

    /// Why `item` is transferred.
    func cause(of item: AeroDownloadItem) -> AeroTransferCause {
        askedDownloads.contains(item) ? .asked : .automatic
    }

    /// Takes note that the pilot wants `items` now, also those that are in the queue already.
    func ask(for items: some Sequence<AeroDownloadItem>) {
        askedDownloads.formUnion(items)
        stoppedDownloads.subtract(items)
        isWaitingForWiFi = false
    }

    /// Takes the wish for `items` back, so that they do not come by themselves either.
    func stop(_ items: some Sequence<AeroDownloadItem>) {
        askedDownloads.subtract(items)
        stoppedDownloads.formUnion(items)
    }

    /// Takes `item` out of the queue, to be fetched when a connection comes that costs nothing.
    func holdBack(_ item: AeroDownloadItem, entryId: String) {
        activity[item] = nil
        activity.cancelEntry(id: entryId)
        isWaitingForWiFi = true
    }
}
