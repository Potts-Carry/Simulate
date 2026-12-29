import Foundation

/// What the published lists offer. The lists have hundreds of entries, so everything here runs
/// away from the main thread and the store only takes over the result.
struct AeroCatalog: Sendable {
    let entries: [RemoteAeroManifestEntry]
    /// Entries of every product, newest edition first.
    let editions: [AeroDataAuthority: [RemoteAeroManifestEntry]]
    let chartSets: [ChartSet: ChartSetListing]

    private init(entries: [RemoteAeroManifestEntry], at date: Date) {
        self.entries = entries
        var editions: [AeroDataAuthority: [RemoteAeroManifestEntry]] = [:]
        for entry in entries {
            guard let authority = AeroDataAuthority.fromManifestSlug(entry.authority, fileName: entry.file ?? entry.url)
            else { continue }
            editions[authority, default: []].append(entry)
        }
        self.editions = editions.mapValues { $0.sorted { $0.effectiveOn > $1.effectiveOn } }
        chartSets = Dictionary(uniqueKeysWithValues: ChartSet.all.map { set in
            (set, ChartSetListing(
                current: ChartSheets.sheets(in: entries, at: date, set: set),
                upcoming: ChartSheets.upcomingSheets(in: entries, at: date, set: set)
            ))
        })
    }

    /// One list as it came from a server or from the copy kept here.
    struct List: Sendable {
        var entries: [RemoteAeroManifestEntry]
        let ipnsNames: [String: String]

        /// `isLive` is false for a fixed or kept copy of a list.
        @concurrent static func read(_ data: Data, isLive: Bool = false) async -> List {
            var entries = AeroDataPackStore.parseRemoteManifestEntries(data)
            if isLive {
                for index in entries.indices { entries[index].isFromLiveList = true }
            }
            return List(entries: entries, ipnsNames: AeroDataPackStore.parseIpnsNames(data))
        }
    }

    /// The lists as they are kept on the device, for a start without a connection.
    struct Kept: Codable, Sendable {
        /// When the publisher gave them.
        let readAt: Date
        /// The day for which editions were chosen then. Only a test of the validity makes it another one.
        let referenceDate: Date
        let entries: [RemoteAeroManifestEntry]

        @concurrent func write(to file: URL) async {
            guard let data = try? JSONEncoder().encode(self) else { return }
            try? data.write(to: file, options: .atomic)
        }

        @concurrent static func read(from file: URL) async -> Kept? {
            guard let data = try? Data(contentsOf: file) else { return nil }
            return try? JSONDecoder().decode(Kept.self, from: data)
        }

        /// The catalog for `date`. `nil` once a product has no edition any more that had one when the
        /// lists were read: a newer one is out then, and these lists do not know it.
        @concurrent func catalog(at date: Date) async -> AeroCatalog? {
            let catalog = await AeroCatalog.merging([entries], at: date)
            let isOutdated = catalog.editions.values.contains { editions in
                editions.contains { $0.isInEffect(at: referenceDate) } && !editions.contains { $0.isInEffect(at: date) }
            }
            return entries.isEmpty || isOutdated ? nil : catalog
        }
    }

    /// The catalog of `lists`, for the editions in effect at `date`.
    @concurrent static func merging(_ lists: [[RemoteAeroManifestEntry]], at date: Date) async -> AeroCatalog {
        var merged: [RemoteAeroManifestEntry] = []
        for list in lists { AeroDataPackStore.mergeManifestEntries(&merged, incoming: list) }
        return AeroCatalog(entries: merged, at: date)
    }
}

private extension RemoteAeroManifestEntry {
    func isInEffect(at date: Date) -> Bool {
        guard let effectiveFrom, let effectiveUntil else { return false }
        return effectiveFrom <= date && date < effectiveUntil
    }
}
