import Foundation
import os

/// The terrain of the pilot's areas: when it has to be fetched, and fetching it. The other products
/// of an area are whole files; see ``keep(_:isAsked:)``.
extension AeroDataPackStore {
    private enum Need {
        /// No area wants terrain, or all of it is on the device whole.
        case nothing
        /// The lists of today do not say.
        case unclear
        case archive(AreaTerrain.Contents, from: AreaTerrain.Sources)
    }

    private static let entryId = "areas/terrain"
    /// Left free beside the archive itself.
    private static let spareRoom: Int64 = 200_000_000

    /// Holds the archive.
    var areaTerrainDirectory: URL {
        (chartSetsDirectory ?? ChartSet.terrainRegions.defaultRootDirectory.deletingLastPathComponent())
            .appendingPathComponent("terrain-areas", isDirectory: true)
    }

    private func need(for choice: OfflineChoice, plan: OfflinePlan) -> Need {
        guard choice.products.contains(.terrain), !choice.areas.isEmpty else { return .nothing }
        // Without a plan nobody can say what is wanted, and nothing may go.
        guard plan.areas.count == choice.areas.count else { return .unclear }
        let areas = plan.areas.filter { !$0.ended }
        guard !areas.isEmpty else { return .nothing }
        let files = plan.files.filter { $0.product == .terrain && !$0.areas.isEmpty }
        guard areas.allSatisfy(\.known), !files.isEmpty else { return .unclear }
        let keys = Set(files.map(\.key))
        let listed = listedTerrain
        let wanted = listed.filter { keys.contains($0.key) }
        let missing = wanted.filter { !isSheetInstalled($0) }
        guard !missing.isEmpty else { return wanted.isEmpty ? .unclear : .nothing }

        let wantedBy = Set(files.flatMap(\.areas))
        let held = wanted.compactMap { sheet in
            installedFile(of: sheet).map { (sheet.sha256Hex, TileArchiveSource(url: $0, bytes: sheet.bytes)) }
        }
        let contents = AreaTerrain.Contents(
            places: choice.areas.filter { wantedBy.contains($0.id) }.map(\.place),
            sources: missing.map(\.sha256Hex), heldWhole: held.map(\.0)
        )
        // What was cut out of an edition that is gone does not fit the others any more.
        let known = Set(listed.map(\.sha256Hex))
        let current = areaTerrain.flatMap {
            known.isSuperset(of: $0.contents.sources) || contents.isPart(of: $0.contents) ? $0 : nil
        }
        let published = missing.compactMap { sheet in
            URL(string: sheet.url).map { (sheet.sha256Hex, TileArchiveSource(url: $0, bytes: sheet.bytes)) }
        }
        return .archive(contents, from: AreaTerrain.Sources(published: published, heldWhole: held, current: current))
    }

    private var listedTerrain: [ChartSheets.Sheet] {
        [ChartSet.terrainRegions, .terrainGlobal].flatMap { currentSheets(of: $0) }
    }

    private var need: Need { need(for: subscriptions.offline, plan: offlinePlan) }

    /// The archive to make, or `nil` when the one that is here is right.
    private var dueAreaTerrain: (contents: AreaTerrain.Contents, sources: AreaTerrain.Sources)? {
        guard case .archive(let contents, let sources) = need, contents != areaTerrain?.contents else { return nil }
        return (contents, sources)
    }

    /// Whether the terrain of `area` is on the device.
    public func hasTerrain(of area: OfflineArea) -> Bool {
        if let contents = areaTerrain?.contents, contents.places.contains(area.place) {
            let whole = Set(listedTerrain.filter(isSheetInstalled).map(\.sha256Hex))
            if whole.isSuperset(of: contents.heldWhole) { return true }
        }
        let choice = subscriptions.offline
        let isChosen = choice.products.contains(.terrain) && choice.areas.contains(area)
        let plan = isChosen ? offlinePlan : offlinePlan(for: OfflineChoice(products: [.terrain], areas: [area]))
        let files = plan.files.filter { $0.product == .terrain && $0.areas.contains(area.id) }
        return !files.isEmpty && files.allSatisfy(\.installed)
    }

    /// How much terrain would have to be fetched for another choice.
    public func terrainToFetch(for choice: OfflineChoice) async throws -> Int64 {
        guard case .archive(let contents, let sources) = need(for: choice, plan: offlinePlan(for: choice)),
              contents != areaTerrain?.contents else { return 0 }
        let session = URLSession(configuration: AeroTransferCause.asked.configuration())
        defer { session.finishTasksAndInvalidate() }
        return try await AreaTerrain.prepare(
            contents, from: sources, indexes: terrainIndexDirectory, reads: TileArchiveReads(session: session)
        ).bytesToFetch
    }

    private var terrainIndexDirectory: URL {
        cachesDirectoryUrl.appendingPathComponent("terrain-indexes", isDirectory: true)
    }

    // MARK: Fetching

    /// Whether terrain is wanted that has to come from outside.
    public var isAreaTerrainMissing: Bool { dueAreaTerrain.map { !isLocal($0) } ?? false }

    /// Space that the terrain of the areas takes.
    public var areaTerrainBytes: Int64 { areaTerrain?.source.bytes ?? 0 }

    private func isLocal(_ due: (contents: AreaTerrain.Contents, sources: AreaTerrain.Sources)) -> Bool {
        due.sources.current.map { due.contents.isPart(of: $0.contents) } ?? false
    }

    /// Makes the archive that is due because the pilot wants it now.
    func askForAreaTerrain() {
        guard dueAreaTerrain != nil else { return }
        ask(for: [.areaTerrain])
        fetchAreaTerrain()
    }

    /// Makes the archive that is due. `isLocalOnly` leaves it at one that needs no connection.
    func fetchAreaTerrain(isLocalOnly: Bool = false) {
        guard let due = dueAreaTerrain, areaTerrainUnderWay != due.contents,
              !stoppedDownloads.contains(.areaTerrain), !isLocalOnly || isLocal(due) else { return }
        let before = cancelAreaTerrain()
        let sheets = sheetQueueTask
        areaTerrainUnderWay = due.contents
        activity[.areaTerrain] = .queued
        areaTerrainTask = Task { [weak self] in
            await before?.value
            // One transfer at a time. A region that comes whole is not cut either.
            await sheets?.value
            guard !Task.isCancelled else { return }
            await self?.makeAreaTerrain()
        }
    }

    /// Takes the archive out of the queue. Its task may still have to come to an end.
    @discardableResult
    func cancelAreaTerrain() -> Task<Void, Never>? {
        guard let running = areaTerrainTask else { return nil }
        running.cancel()
        areaTerrainTask = nil
        areaTerrainUnderWay = nil
        activity[.areaTerrain] = nil
        activity.cancelEntry(id: Self.entryId)
        return running
    }

    /// Stops the transfer until it is asked for again.
    public func stopAreaTerrain() {
        stop([.areaTerrain])
        cancelAreaTerrain()
    }

    /// Stops a transfer that is for something else than what is wanted now.
    func dropOutdatedAreaTerrain() {
        guard let underWay = areaTerrainUnderWay, underWay != dueAreaTerrain?.contents else { return }
        cancelAreaTerrain()
    }

    /// Deletes the archive when no area wants one.
    func removeUnneededAreaTerrain() {
        guard areaTerrain != nil, case .nothing = need else { return }
        cancelAreaTerrain()
        areaTerrain = nil
        AreaTerrain.clear(areaTerrainDirectory)
        bumpRevision(of: .terrainRegions)
    }

    private func makeAreaTerrain() async {
        do {
            if let due = dueAreaTerrain {
                areaTerrainUnderWay = due.contents
                let made = try await make(due.contents, from: due.sources)
                try Task.checkCancellation()
                areaTerrain = made
                AreaTerrain.clear(areaTerrainDirectory, except: made)
                bumpRevision(of: .terrainRegions)
            }
            activity[.areaTerrain] = nil
            activity.finishEntry(id: Self.entryId)
            askedDownloads.remove(.areaTerrain)
        } catch {
            // Whoever stops it has cleared the queue, and may have started it again for something else.
            guard !Task.isCancelled else { return }
            if AeroTransferCause.isHeldBack(error) {
                holdBack(.areaTerrain, entryId: Self.entryId)
            } else {
                activity[.areaTerrain] = .failed(error.localizedDescription)
                activity.finishEntry(id: Self.entryId)
                askedDownloads.remove(.areaTerrain)
            }
        }
        areaTerrainTask = nil
        areaTerrainUnderWay = nil
    }

    private func make(_ contents: AreaTerrain.Contents, from sources: AreaTerrain.Sources) async throws -> AreaTerrain {
        let session = URLSession(configuration: cause(of: .areaTerrain).configuration())
        defer { session.finishTasksAndInvalidate() }
        let reads = TileArchiveReads(session: session)
        let making = try await AreaTerrain.prepare(contents, from: sources, indexes: terrainIndexDirectory, reads: reads)
        try Task.checkCancellation()
        if let room = freeRoom(), room < making.bytes + Self.spareRoom {
            throw AreaTerrain.Failure.noRoom(needed: making.bytes)
        }
        activity.enqueueEntry(AeroDownloadQueueEntry(
            id: Self.entryId, item: .areaTerrain, title: "Terrain", category: "Areas",
            totalBytes: making.bytesToFetch, phase: .downloading(0)
        ))
        activity[.areaTerrain] = .downloading(0)
        let gate = OSAllocatedUnfairLock(initialState: AeroProgressGate())
        return try await AreaTerrain.make(making, in: areaTerrainDirectory, reads: reads) { [weak self] fraction in
            guard gate.withLock({ $0.admits(fraction, at: .now) }) else { return }
            Task { @MainActor in self?.recordAreaTerrain(fraction, of: contents) }
        }
    }

    private func recordAreaTerrain(_ fraction: Double, of contents: AreaTerrain.Contents) {
        guard areaTerrainUnderWay == contents, activity.phase(of: .areaTerrain)?.isActive == true else { return }
        activity[.areaTerrain] = fraction >= 0.999 ? .verifying : .downloading(fraction)
        activity.updateEntryProgress(id: Self.entryId, fraction: fraction)
    }
}
