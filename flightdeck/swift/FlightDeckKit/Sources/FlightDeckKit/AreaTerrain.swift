import Foundation

/// The ground heights of the pilot's areas: one archive with the tiles they cover and no others. A
/// published region is a gigabyte or more, and a flight needs a few hundred of its tiles.
public struct AreaTerrain: Equatable, Sendable {
    /// What an archive holds. An archive is the right one as long as this is what is wanted.
    struct Contents: Codable, Equatable, Sendable {
        let places: [OfflinePlace]
        /// SHA-256 of the published archives the tiles are from.
        let sources: [String]
        /// SHA-256 of the archives that are on the device whole, so that their tiles are left out.
        let heldWhole: [String]

        /// The order of the arguments means nothing.
        init(places: some Sequence<OfflinePlace>, sources: some Sequence<String>, heldWhole: some Sequence<String>) {
            self.places = Set(places).sorted { Self.text($0) < Self.text($1) }
            self.sources = Set(sources).sorted()
            self.heldWhole = Set(heldWhole).sorted()
        }

        private static func text(_ place: OfflinePlace) -> String {
            let encoder = JSONEncoder()
            encoder.outputFormatting = .sortedKeys
            return (try? encoder.encode(place)).map { String(decoding: $0, as: UTF8.self) } ?? ""
        }

        /// Whether an archive with `other` has every tile this one needs.
        func isPart(of other: Contents) -> Bool {
            Set(places).isSubset(of: other.places) && Set(sources).isSubset(of: other.sources)
                && Set(other.heldWhole).isSubset(of: heldWhole)
        }
    }

    enum Failure: LocalizedError, Equatable {
        case unreadableArchive, changedArchive
        case noRoom(needed: Int64)

        var errorDescription: String? {
            switch self {
            case .unreadableArchive: "The terrain could not be read."
            case .changedArchive: "The published terrain has changed. Check for new editions."
            case .noRoom(let needed):
                "Not enough space. The terrain needs \(needed.formatted(.byteCount(style: .file)))."
            }
        }
    }

    let contents: Contents
    /// The archive on the device.
    let source: TileArchiveSource

    var file: URL { source.url }

    init(file: URL, contents: Contents) {
        self.contents = contents
        let size = (try? file.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0
        source = TileArchiveSource(url: file, bytes: Int64(size))
    }

    // MARK: Finding and removing

    private static let archiveExtension = "pmtiles"
    private static let contentsExtension = "json"

    /// The archive in `folder`.
    static func find(in folder: URL) -> AreaTerrain? {
        let files = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? []
        return files.lazy.filter { $0.pathExtension == contentsExtension }.compactMap { described in
            let file = described.deletingPathExtension().appendingPathExtension(archiveExtension)
            guard let data = try? Data(contentsOf: described),
                  let contents = try? JSONDecoder().decode(Contents.self, from: data),
                  PmtilesArchiveReader(filePath: file.path) != nil else { return nil }
            return AreaTerrain(file: file, contents: contents)
        }.first
    }

    /// Deletes everything in `folder` but `kept`.
    static func clear(_ folder: URL, except kept: AreaTerrain? = nil) {
        let files = (try? FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? []
        let name = kept?.file.deletingPathExtension().lastPathComponent
        for file in files where file.deletingPathExtension().lastPathComponent != name {
            try? AeroRemoval.remove(file)
        }
    }

    // MARK: Making

    /// The archives to take tiles from.
    struct Sources: Sendable {
        /// Published ones, by SHA-256.
        var published: [(digest: String, source: TileArchiveSource)]
        /// Those on the device whole, by SHA-256.
        var heldWhole: [(digest: String, file: TileArchiveSource)]
        /// The archive of the areas so far, unless it holds tiles of an edition that is gone.
        var current: AreaTerrain?
    }

    /// An archive that is about to be made.
    struct Making: Sendable {
        let contents: Contents
        fileprivate let cut: TerrainCut
        fileprivate let sources: [TileArchiveSource]
        /// The archive of the areas so far, whose tiles only have to be copied.
        fileprivate let current: TileArchiveSource?

        /// Size of the archive.
        var bytes: Int64 { Int64(cut.start.count) + cut.reads.reduce(0) { $0 + Int64($1.length) } }
        /// How much of it has to be fetched.
        var bytesToFetch: Int64 {
            cut.reads.reduce(0) { sources[$1.source] == current ? $0 : $0 + Int64($1.length) }
        }
    }

    /// Works out how to make the archive with `contents`. `indexes` is a folder that keeps the
    /// indexes of published archives.
    @concurrent static func prepare(
        _ contents: Contents, from all: Sources, indexes: URL, reads: TileArchiveReads
    ) async throws -> Making {
        var sources = [all.current?.source].compactMap { $0 }
        var published: [TileArchiveIndex] = []
        for source in sources { published.append(try await index(of: source, reads: reads)) }
        // An archive that only gets smaller needs nothing from outside.
        if all.current.map({ contents.isPart(of: $0.contents) }) != true {
            for (digest, source) in all.published {
                published.append(try await index(of: source, digest: digest, kept: indexes, reads: reads))
                sources.append(source)
            }
        }
        var held: [TileArchiveIndex] = []
        for (_, file) in all.heldWhole { held.append(try await index(of: file, reads: reads)) }
        let cut = try TerrainCut(places: contents.places, published: published, held: held)
        return Making(contents: contents, cut: cut, sources: sources, current: all.current?.source)
    }

    private static func index(of source: TileArchiveSource, reads: TileArchiveReads) async throws -> TileArchiveIndex {
        try await TileArchiveIndex { try await reads.read(source, offset: $0, length: $1) }
    }

    private static func index(
        of source: TileArchiveSource, digest: String, kept folder: URL, reads: TileArchiveReads
    ) async throws -> TileArchiveIndex {
        let file = folder.appendingPathComponent(digest)
        if let stored = try? Data(contentsOf: file), let known = TileArchiveIndex(stored: stored) { return known }
        let fetched = try await index(of: source, reads: reads)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try? fetched.stored.write(to: file, options: .atomic)
        return fetched
    }

    /// Makes the archive in `folder`. The one that is there stays as it is until the new one is
    /// complete, and after that until it is cleared away. `onProgress` gets the part that is done.
    @concurrent static func make(
        _ making: Making, in folder: URL, reads: TileArchiveReads,
        onProgress: @escaping @Sendable (Double) -> Void = { _ in }
    ) async throws -> AreaTerrain {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        AeroChartTileProxy.markExcludedFromBackup(folder)
        let description = try JSONEncoder().encode(making.contents)
        let name = UUID().uuidString
        let part = folder.appendingPathComponent(name).appendingPathExtension("part")
        do {
            try await write(making, to: part, reads: reads, onProgress: onProgress)
            guard let written = PmtilesArchiveReader(filePath: part.path), written.holdsOnlyWholePictures() else {
                throw Failure.unreadableArchive
            }
            let file = part.deletingPathExtension().appendingPathExtension(archiveExtension)
            try FileManager.default.moveItem(at: part, to: file)
            // Only with its description is it found, so that comes last.
            try description.write(
                to: part.deletingPathExtension().appendingPathExtension(contentsExtension), options: .atomic
            )
            return AreaTerrain(file: file, contents: making.contents)
        } catch {
            try? FileManager.default.removeItem(at: part)
            throw error
        }
    }

    /// Size of the part of the archive that is for `place`. Tiles that two places need count for both.
    @concurrent func bytes(of place: OfflinePlace) async throws -> Int64 {
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        let index = try await TileArchiveIndex { offset, length in
            try handle.seek(toOffset: offset)
            return try handle.read(upToCount: Int(length)) ?? Data()
        }
        return try TerrainCut(places: [place], published: [index], held: []).reads.reduce(0) { $0 + Int64($1.length) }
    }

    /// Reads that are under way at the same time.
    private static let concurrentReads = 4

    private static func write(
        _ making: Making, to file: URL, reads: TileArchiveReads, onProgress: @escaping @Sendable (Double) -> Void
    ) async throws {
        try making.cut.start.write(to: file)
        let handle = try FileHandle(forWritingTo: file)
        defer { try? handle.close() }
        var at = UInt64(making.cut.start.count)
        var waiting = making.cut.reads.map { read in
            defer { at += read.length }
            return (read: read, at: at)
        }[...]
        let total = max(Double(making.bytes - Int64(making.cut.start.count)), 1)
        var done = 0.0
        try await withThrowingTaskGroup(of: (UInt64, Data).self) { group in
            func startNext() {
                guard let (read, at) = waiting.popFirst() else { return }
                let source = making.sources[read.source]
                group.addTask { (at, try await reads.read(source, offset: read.offset, length: read.length)) }
            }
            for _ in 0..<concurrentReads { startNext() }
            while let (at, data) = try await group.next() {
                try handle.seek(toOffset: at)
                try handle.write(contentsOf: data)
                done += Double(data.count)
                onProgress(done / total)
                startNext()
            }
        }
    }
}
