import Foundation

/// Combined availability of a chart overlay across per-sheet ChartSets and single-archive packs.
public enum AeroChartOverlayStatus: Equatable, Sendable {
    case valid(badge: String, installedCount: Int?, listedCount: Int?)
    case expired
    case notYetEffective
    case notDownloaded

    public var isValidForUse: Bool {
        if case .valid = self { return true }
        return false
    }

    public var isExpiredInvalid: Bool {
        if case .expired = self { return true }
        return false
    }
}

/// Subscribing to, downloading and removing members of a ``ChartSet``: Sectional sheets and d-TPP
/// volumes. Members of every set share one queue, so downloads run one at a time.
extension AeroDataPackStore {
    /// Where members of `set` are, or `nil` for the usual place.
    func root(of set: ChartSet) -> URL? {
        chartSetsDirectory?.appendingPathComponent(set.directoryName, isDirectory: true)
    }

    private func installedMembers(of set: ChartSet, root: URL? = nil) -> ChartSheets.InstalledMembers {
        let root = root ?? self.root(of: set)
        let key = ChartSetSnapshotKey(set: set, rootPath: ChartSheets.folderKey(of: set, root: root))
        let storeRev = chartSetRevisions[set] ?? 0
        let diskRev = ChartSheets.diskMutationRevision(for: set, root: root)
        if let cached = chartSetSnapshotCache[key],
           cached.storeRevision == storeRev,
           cached.diskMutationRevision == diskRev {
            return cached.members
        }
        chartSetCacheMissCount &+= 1
        let members = ChartSheets.InstalledMembers(ChartSheets.installedRecords(set: set, root: root))
        chartSetSnapshotCache[key] = CachedChartSetSnapshot(
            storeRevision: storeRev,
            diskMutationRevision: diskRev,
            members: members
        )
        return members
    }

    /// Summary of verified installed members of `set` at `utc` (defaulting to the store clock).
    public func chartSetInstallSummary(
        for set: ChartSet,
        at utc: Date? = nil,
        root: URL? = nil
    ) -> ChartSheets.SetInstallSummary {
        _ = chartSetRevisions[set]
        if set == .sectional { _ = sectionalSheetRevision }
        if set == .dtppVolumes { _ = dtppVolumeRevision }
        let refUtc = utc ?? effectiveReferenceUtc
        return ChartSheets.installSummary(from: installedMembers(of: set, root: root).entries, at: refUtc)
    }

    /// Unified availability of the US VFR Sectional overlay across downloaded per-sheet ChartPacks
    /// (`ChartSet.sectional`) and any legacy single-file `.faaVfrSectional` archive.
    public func usVfrChartStatus(
        at utc: Date? = nil,
        sectionalRoot: URL? = nil
    ) -> AeroChartOverlayStatus {
        let refUtc = utc ?? effectiveReferenceUtc
        let summary = chartSetInstallSummary(for: .sectional, at: refUtc, root: sectionalRoot)
        let legacy = validity(for: .faaVfrSectional, at: refUtc)
        if summary.validCount > 0 {
            let listed = currentSheets(of: .sectional).count
            let airac = AiracCycleGrid.airacCode(at: summary.activeEffectiveFromUtc ?? refUtc)
            let badge = (listed > 0 && summary.validCount < listed) ? "\(summary.validCount)/\(listed)" : airac
            return .valid(
                badge: badge,
                installedCount: summary.validCount,
                listedCount: listed > 0 ? listed : nil
            )
        }
        if case .valid(let pack, _, _) = legacy {
            return .valid(badge: pack.airacCode, installedCount: nil, listedCount: nil)
        }
        if summary.expiredCount > 0 || legacy.isExpiredInvalid {
            return .expired
        }
        if summary.upcomingOnlyCount > 0 {
            return .notYetEffective
        }
        if case .notYetEffective = legacy {
            return .notYetEffective
        }
        return .notDownloaded
    }

    /// Listed members of `set` in effect now.
    public func currentSheets(of set: ChartSet) -> [ChartSheets.Sheet] {
        listing(of: set).current
    }

    /// The published members of `set`.
    private func listing(of set: ChartSet) -> ChartSetListing {
        chartSetListings[set] ?? .empty
    }

    /// Listed members of `set` of the next edition.
    public func upcomingSheets(of set: ChartSet) -> [ChartSheets.Sheet] {
        listing(of: set).upcoming
    }

    /// Sectional chart-pack sheets the manifest lists for the cycle in effect, by title.
    public var sectionalSheets: [ChartSheets.Sheet] { currentSheets(of: .sectional) }
    /// Sectional sheets of the next edition, listed ahead of its effective date.
    public var upcomingSectionalSheets: [ChartSheets.Sheet] { upcomingSheets(of: .sectional) }
    /// FAA d-TPP volumes of the edition in effect.
    public var dtppVolumes: [ChartSheets.Sheet] { currentSheets(of: .dtppVolumes) }
    /// FAA d-TPP volumes of the next edition.
    public var upcomingDtppVolumes: [ChartSheets.Sheet] { upcomingSheets(of: .dtppVolumes) }

    /// Whether `sheet` is installed and verified.
    public func isSheetInstalled(_ sheet: ChartSheets.Sheet) -> Bool {
        _ = chartSetRevisions[sheet.chartSet] // re-evaluate observers after an install or removal
        return installedMembers(of: sheet.chartSet).contains(sheet)
    }

    /// Where `sheet` is on the device.
    func installedFile(of sheet: ChartSheets.Sheet) -> URL? {
        installedMembers(of: sheet.chartSet).entries.first { $0.sha256Hex == sheet.sha256Hex }?.file
    }

    /// Paths of the terrain here: that of the areas, and the packs in effect now (or at `utc`), regions
    /// before the global pack.
    public func installedTerrainPaths(at utc: Date? = nil) -> [String] {
        _ = chartSetRevisions[.terrainRegions]
        _ = chartSetRevisions[.terrainGlobal]
        let refUtc = utc ?? effectiveReferenceUtc
        let ofAreas = [areaTerrain?.file.path].compactMap { $0 }
        return ofAreas + [ChartSet.terrainRegions, .terrainGlobal]
            .flatMap { ChartSheets.installedPaths(from: installedMembers(of: $0).entries, at: refUtc) }
    }

    /// Whether `sheet` is installed and verified.
    public func isSectionalSheetInstalled(_ sheet: SectionalChartpack.Sheet) -> Bool {
        isSheetInstalled(sheet)
    }

    /// Paths of the installed Sectional sheets in effect now (or at `utc`), for the map's chart-pack layer.
    public func installedSectionalSheetPaths(at utc: Date? = nil) -> [String] {
        _ = sectionalSheetRevision
        let refUtc = utc ?? effectiveReferenceUtc
        return ChartSheets.installedPaths(from: installedMembers(of: .sectional).entries, at: refUtc)
    }

    /// Paths of the installed d-TPP volumes in effect now (or at `utc`), for the plate viewer.
    public func installedDtppVolumePaths(at utc: Date? = nil) -> [String] {
        _ = dtppVolumeRevision
        let refUtc = utc ?? effectiveReferenceUtc
        return ChartSheets.installedPaths(from: installedMembers(of: .dtppVolumes).entries, at: refUtc)
    }

    /// Whether the member `id` of `set` is subscribed.
    public func isSubscribed(_ id: String, in set: ChartSet) -> Bool {
        subscriptions.sheets.contains(set.keyPrefix + id)
    }

    /// The listed edition of member `id` of `set` in effect now.
    public func currentSheet(id: String, in set: ChartSet) -> ChartSheets.Sheet? {
        listing(of: set).current(id)
    }

    /// The listed next edition of member `id` of `set`.
    public func upcomingSheet(id: String, in set: ChartSet) -> ChartSheets.Sheet? {
        listing(of: set).upcoming(id)
    }

    /// Where member `id` of `set` is, when that is published.
    public func area(ofSheet id: String, in set: ChartSet) -> CoverageArea? {
        listing(of: set).area(id)
    }

    /// Slugs of every listed member of `set`, current or next edition, sorted by title.
    public func listedSheetIds(in set: ChartSet) -> [String] {
        listing(of: set).ids
    }

    /// Subscribes to members `ids` of `set` and downloads their current and next editions.
    public func downloadSheets(ids: [String], in set: ChartSet) {
        subscriptions.subscribe(sheets: ids.map { set.keyPrefix + $0 })
        ask(for: ids.map { .sheet(set.keyPrefix + $0) })
        let wanted = Set(ids)
        startSheetQueue(for: wantedSheetsMissing().filter { $0.chartSet == set && wanted.contains($0.id) })
    }

    /// Subscribes to every listed member of `set` and downloads them all.
    public func downloadAllSheets(in set: ChartSet) {
        downloadSheets(ids: listedSheetIds(in: set), in: set)
    }

    /// Unsubscribes from member `id` of `set` and deletes every installed edition of it.
    public func removeSheet(id: String, in set: ChartSet) {
        removeSheets(ids: [id], in: set)
    }

    /// Unsubscribes from members `ids` of `set` and deletes every installed edition of those that no
    /// area needs.
    public func removeSheets(ids: some Collection<String>, in set: ChartSet) {
        guard !ids.isEmpty else { return }
        subscriptions.unsubscribe(sheets: ids.map { set.keyPrefix + $0 })
        let left = Set(handToAreas(ids.map { .sheet(set.keyPrefix + $0) }))
        deleteSheets(ids: ids.filter { left.contains(.sheet(set.keyPrefix + $0)) }, in: set)
    }

    /// Deletes every installed edition of members `ids` of `set`.
    func deleteSheets(ids: some Collection<String>, in set: ChartSet) {
        guard !ids.isEmpty else { return }
        for id in ids {
            let item = AeroDownloadItem.sheet(set.keyPrefix + id)
            do {
                try ChartSheets.removeAllEditions(of: id, set: set, root: root(of: set))
                activity[item] = nil
            } catch {
                activity[item] = .failed("Remove failed: \(error.localizedDescription)")
            }
        }
        // Once for all of them: the map opens the remaining files again each time.
        bumpRevision(of: set)
    }

    /// Stops `set`'s downloads, unsubscribes from all its members and deletes them.
    public func removeAllSheets(in set: ChartSet) {
        stopSheetDownloads(in: set)
        let installed = ChartSheets.installedSheetIds(in: installedMembers(of: set).entries)
        let subscribed = subscriptions.sheets.filter(set.ownsKey).map(set.memberId(ofKey:))
        removeSheets(ids: installed.union(subscribed), in: set)
    }

    /// Stops `set`'s downloads. Members with no edition on the device are unsubscribed, so they
    /// do not resume on the next launch; installed members stay and keep updating later.
    public func stopSheetDownloads(in set: ChartSet) {
        let stopping = activeSheets().filter { $0.chartSet == set }
        let others = activeSheets().filter { $0.chartSet != set }
        cancelSheetQueue()
        let installed = ChartSheets.installedSheetIds(in: installedMembers(of: set).entries)
        stop(stopping.map { .sheet($0.key) })
        for sheet in stopping where !installed.contains(sheet.id) {
            subscriptions.set(.sheet(sheet.key), subscribed: false)
        }
        startSheetQueue(for: others)
    }

    /// Stops downloading member `id` of `set` and lets the rest of the queue carry on. A member
    /// with no edition on the device is unsubscribed.
    public func stopSheetDownload(id: String, in set: ChartSet) {
        let others = activeSheets().filter { !($0.chartSet == set && $0.id == id) }
        cancelSheetQueue()
        stop([.sheet(set.keyPrefix + id)])
        if !ChartSheets.installedSheetIds(in: installedMembers(of: set).entries).contains(id) {
            subscriptions.set(.sheet(set.keyPrefix + id), subscribed: false)
        }
        startSheetQueue(for: others)
    }

    /// Takes out of both queues what nothing asks for any more.
    func dropUnwantedDownloads() {
        let products = productQueuePending.filter { !isWanted(.product($0)) }
        if !products.isEmpty { takeOutOfQueue(Set(products)) }
        let active = activeSheets()
        let wanted = active.filter { isWanted(.sheet($0.key)) }
        guard wanted.count < active.count else { return }
        cancelSheetQueue()
        startSheetQueue(for: wanted)
    }

    /// Stops the queue; subscriptions and installed members stay.
    public func cancelSheetQueue() {
        sheetQueueTask?.cancel()
        sheetQueueTask = nil
        sheetQueuePending = []
        activity.resetSheetQueueProgress()
        for item in activity.items {
            if case .sheet = item { activity[item] = nil }
        }
        let sheetEntryIds = activity.queueEntries.compactMap { entry -> String? in
            if case .sheet = entry.item { return entry.id }
            return nil
        }
        for id in sheetEntryIds {
            activity.cancelEntry(id: id)
        }
        activity.resetBatchIfIdle()
    }

    /// Editions of wanted members of every set, current and next, listed but not installed.
    func wantedSheetsMissing() -> [ChartSheets.Sheet] {
        let listed = ChartSet.all.flatMap { currentSheets(of: $0) + upcomingSheets(of: $0) }
        let wanted = wantedSheets
        return listed.filter { sheet in
            wanted.contains(sheet.key)
                && !installedMembers(of: sheet.chartSet).contains(sheet)
        }
    }

    /// Tells the screens and the map that members of `set` came or went. `found` spares them the
    /// scan of its folder, when that was done already.
    func bumpRevision(
        of set: ChartSet, found: (members: ChartSheets.InstalledMembers, revision: UInt64)? = nil
    ) {
        chartSetSnapshotCache = chartSetSnapshotCache.filter { $0.key.set != set }
        let revision = (chartSetRevisions[set] ?? 0) &+ 1
        if let found {
            let key = ChartSetSnapshotKey(set: set, rootPath: ChartSheets.folderKey(of: set, root: root(of: set)))
            chartSetSnapshotCache[key] = CachedChartSetSnapshot(
                storeRevision: revision, diskMutationRevision: found.revision, members: found.members
            )
        }
        chartSetRevisions[set] = revision
        if set == .terrainGlobal || set == .terrainRegions {
            AeroChartTileProxy.shared.terrainTiles.configure(paths: installedTerrainPaths())
        }
        if set == .sectional { sectionalSheetRevision &+= 1 }
        if set == .dtppVolumes { dtppVolumeRevision &+= 1 }
    }

    /// Whether any member of `set` is queued or transferring.
    public func isDownloading(in set: ChartSet) -> Bool {
        activity.activeItems.contains { item in
            if case .sheet(let key) = item { return set.ownsKey(key) }
            return false
        }
    }

    /// Members queued or transferring, in queue order.
    private func activeSheets() -> [ChartSheets.Sheet] {
        sheetQueuePending.filter { activity.phase(of: .sheet($0.key))?.isActive ?? false }
    }

    private static func categoryLabel(for set: ChartSet) -> String {
        switch set {
        case .dtppVolumes: "Procedures"
        case .terrainGlobal: "World Terrain"
        case .terrainRegions: "Detailed Terrain"
        default: "Sectional"
        }
    }

    private static func sheetEntryId(_ sheet: ChartSheets.Sheet) -> String {
        "sheet:\(sheet.key):\(sheet.effectiveDate)"
    }

    /// Appends `sheets` to the download queue. Members download one at a time: public gateways
    /// rate-limit a burst, and a single transfer already fills the link.
    func startSheetQueue(for sheets: [ChartSheets.Sheet]) {
        let pending = sheets.filter { !(activity.phase(of: .sheet($0.key))?.isActive ?? false) }
        guard !pending.isEmpty else { return }
        let refUtc = effectiveReferenceUtc
        for sheet in pending {
            activity[.sheet(sheet.key)] = .queued
            activity.enqueueEntry(AeroDownloadQueueEntry(
                id: Self.sheetEntryId(sheet),
                item: .sheet(sheet.key),
                title: sheet.title,
                category: Self.categoryLabel(for: sheet.chartSet),
                editionLabel: sheet.effectiveFromUtc > refUtc ? "Next \(sheet.effectiveDate)" : nil,
                totalBytes: sheet.bytes,
                phase: .queued
            ))
        }
        sheetQueuePending += pending
        activity.sheetQueueBytesTotal += pending.reduce(Int64(0)) { $0 + $1.bytes }
        let previous = sheetQueueTask
        sheetQueueTask = Task { @MainActor [weak self] in
            await previous?.value
            for (index, sheet) in pending.enumerated() {
                guard let self, !Task.isCancelled else { return }
                let more = pending.dropFirst(index + 1).contains { $0.key == sheet.key }
                await self.downloadQueuedSheet(sheet, moreOfSameKey: more)
            }
            guard let self, !Task.isCancelled else { return }
            if self.activeSheets().isEmpty {
                self.sheetQueuePending = []
                self.activity.resetSheetQueueProgress()
                self.activity.resetBatchIfIdle()
            }
        }
    }

    private func downloadQueuedSheet(_ sheet: ChartSheets.Sheet, moreOfSameKey: Bool) async {
        let item = AeroDownloadItem.sheet(sheet.key)
        let entryId = Self.sheetEntryId(sheet)
        guard isWanted(item) else {
            activity[item] = nil
            activity.cancelEntry(id: entryId)
            return
        }
        let here = ChartSheets.installedSheetIds(in: installedMembers(of: sheet.chartSet).entries)
        noteArrival(of: item, isHereAlready: here.contains(sheet.id))
        activity[item] = .downloading(0)
        activity.updateEntryProgress(id: entryId, fraction: 0)
        // A stopped queue has started again for the others, which are still asked for.
        defer { if !moreOfSameKey, !Task.isCancelled { askedDownloads.remove(item) } }
        do {
            _ = try await ChartSheets.install(
                sheet, gatewayBaseUrls: activeIpfsGatewayBaseUrls, root: root(of: sheet.chartSet), cause: cause(of: item)
            ) { [weak self] fraction in
                Task { @MainActor in
                    self?.recordTransfer(of: sheet, item: item, entryId: entryId, fraction: fraction)
                }
            }
            settleTransfer(of: sheet)
            guard isWanted(item) else {
                // Removed while it was transferring: drop what just arrived.
                try? ChartSheets.removeAllEditions(of: sheet.id, set: sheet.chartSet, root: root(of: sheet.chartSet))
                activity[item] = nil
                activity.cancelEntry(id: entryId)
                return
            }
            let settled = await ChartSheets.settle(sheet, at: effectiveReferenceUtc, root: root(of: sheet.chartSet))
            guard !Task.isCancelled else {
                // Stopped meanwhile, which took it out of the queue. The file is here all the same.
                bumpRevision(of: sheet.chartSet, found: (settled.members, settled.revision))
                return
            }
            if let failure = settled.error {
                activity[item] = .failed("Older edition not removed: \(failure)")
            } else {
                activity[item] = moreOfSameKey ? .queued : nil
            }
            activity.finishEntry(id: entryId)
            bumpRevision(of: sheet.chartSet, found: (settled.members, settled.revision))
        } catch is CancellationError {
            activity[item] = nil
            activity.cancelEntry(id: entryId)
        } catch where AeroTransferCause.isHeldBack(error) {
            settleTransfer(of: sheet)
            holdBack(item, entryId: entryId)
        } catch {
            // A failed member leaves the queue: count it as done so the bar still reaches the end.
            settleTransfer(of: sheet)
            activity[item] = .failed(error.localizedDescription)
            activity.finishEntry(id: entryId)
        }
    }

    private func recordTransfer(of sheet: ChartSheets.Sheet, item: AeroDownloadItem, entryId: String, fraction: Double) {
        guard activity.phase(of: item)?.isActive == true else { return }
        activity[item] = fraction >= 0.999 ? .verifying : .downloading(fraction)
        activity.updateEntryProgress(id: entryId, fraction: fraction)
        let transferred = Int64(Double(sheet.bytes) * min(max(fraction, 0), 1))
        activity.sheetQueueBytesDone += transferred - activity.sheetBytesInFlight
        activity.sheetBytesInFlight = transferred
    }

    private func settleTransfer(of sheet: ChartSheets.Sheet) {
        activity.sheetQueueBytesDone += sheet.bytes - activity.sheetBytesInFlight
        activity.sheetBytesInFlight = 0
    }
}
