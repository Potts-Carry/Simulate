import flightdeck_ffiFFI
import Foundation

/// Where the tiles of an archive lie: its header, and the two parts of its directory.
struct TileArchiveIndex: Sendable {
    private struct Part: Decodable {
        let offset: UInt64
        let length: UInt64
    }

    private static let headerBytes = 127

    let header: Data
    let root: Data
    let leaves: Data

    /// All of it, as ``init(stored:)`` reads it.
    var stored: Data { header + root + leaves }

    /// Reads the index of an archive whose bytes `read` gives by their place and number.
    init(read: (_ offset: UInt64, _ length: UInt64) async throws -> Data) async throws {
        header = try await read(0, UInt64(Self.headerBytes))
        let (root, leaves) = try Self.parts(of: header)
        self.root = try await read(root.offset, root.length)
        self.leaves = leaves.length == 0 ? Data() : try await read(leaves.offset, leaves.length)
    }

    /// Takes apart what ``stored`` gave, or returns `nil` when that was cut short.
    init?(stored: Data) {
        let stored = Data(stored)
        guard let (root, leaves) = try? Self.parts(of: stored.prefix(Self.headerBytes)),
              UInt64(stored.count) == UInt64(Self.headerBytes) + root.length + leaves.length else { return nil }
        header = Data(stored.prefix(Self.headerBytes))
        self.root = Data(stored.dropFirst(Self.headerBytes).prefix(Int(root.length)))
        self.leaves = Data(stored.suffix(Int(leaves.length)))
    }

    private static func parts(of header: Data) throws -> (root: Part, leaves: Part) {
        let answer = header.withUnsafeBytes { bytes in
            flightdeck_tile_archive_parts_json(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count)
        }
        guard let parts: [Part] = RustAnswer.decode(answer), let root = parts.first, let leaves = parts.last,
              parts.count == 2, root.length + leaves.length <= 64 << 20 else {
            throw AreaTerrain.Failure.unreadableArchive
        }
        return (root, leaves)
    }
}

/// How to make an archive of the terrain of some places: ``start``, and behind it what each of the
/// ``reads`` gives. `flightdeck-map` works it out; see `offline/terrain_cut.rs`.
struct TerrainCut: Sendable {
    /// Bytes to take from one of the archives.
    struct Read: Decodable, Sendable {
        /// Place of the archive in the list that was given.
        let source: Int
        let offset: UInt64
        let length: UInt64
    }

    private struct Plan: Decodable {
        let reads: [Read]
        let tiles: Int
    }

    private struct Request: Encodable {
        struct Lengths: Encodable {
            let root: Int
            let leaves: Int

            init(_ index: TileArchiveIndex) {
                root = index.root.count
                leaves = index.leaves.count
            }
        }
        let places: [OfflinePlace]
        let published: [Lengths]
        let held: [Lengths]
    }

    let start: Data
    let reads: [Read]
    let tiles: Int

    /// Tiles that one of `held` has are left out. Of two in `published` with a tile the first gives it.
    init(places: [OfflinePlace], published: [TileArchiveIndex], held: [TileArchiveIndex]) throws {
        let request = Request(places: places, published: published.map(Request.Lengths.init), held: held.map(Request.Lengths.init))
        let json = String(decoding: try JSONEncoder().encode(request), as: UTF8.self)
        let index = (published + held).reduce(into: Data()) { $0 += $1.stored }
        let cut = index.withUnsafeBytes { bytes in
            json.withCString { flightdeck_terrain_cut($0, bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count) }
        }
        let start = RustAnswer.take(cut.start)
        guard let plan: Plan = RustAnswer.decode(cut.plan_json) else { throw AreaTerrain.Failure.unreadableArchive }
        self.start = start
        reads = plan.reads
        tiles = plan.tiles
    }
}
