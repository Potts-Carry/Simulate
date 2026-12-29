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

    /// Keeps the lists on the device, for a start without a connection.
    @concurrent func keep(at file: URL) async {
        struct Kept: Encodable { let entries: [RemoteAeroManifestEntry] }
        guard let data = try? JSONEncoder().encode(Kept(entries: entries)) else { return }
        try? data.write(to: file, options: .atomic)
    }

    /// The lists kept at `file`, for the editions in effect at `date`.
    @concurrent static func kept(at file: URL, for date: Date) async -> AeroCatalog? {
        guard let data = try? Data(contentsOf: file) else { return nil }
        let list = await List.read(data)
        return list.entries.isEmpty ? nil : await merging([list.entries], at: date)
    }

    /// The catalog of `lists`, for the editions in effect at `date`.
    @concurrent static func merging(_ lists: [[RemoteAeroManifestEntry]], at date: Date) async -> AeroCatalog {
        var merged: [RemoteAeroManifestEntry] = []
        for list in lists { AeroDataPackStore.mergeManifestEntries(&merged, incoming: list) }
        return AeroCatalog(entries: merged, at: date)
    }
}
