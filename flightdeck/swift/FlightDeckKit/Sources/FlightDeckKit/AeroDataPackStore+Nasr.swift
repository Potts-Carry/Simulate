import Foundation

private struct NasrManifest: Decodable {
    struct Upstream: Decodable { let sha256Hex: String }
    struct Tiles: Decodable {
        let sha256Hex: String
        let sizeBytes: Int64
        let minZoom: Int
        let maxZoom: Int
        let bounds: [Double]
        let rebuiltFromSha256Hex: String?
    }

    let airacCode: String
    let effectiveDate: String
    let expiresDate: String
    let effectiveFromUtc: Date
    let effectiveUntilUtc: Date
    let correction: AeroPackCorrection?
    let upstreamNasr: Upstream?
    let airspacePmtiles: Tiles?

    static func load(from url: URL) -> NasrManifest? {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        decoder.dateDecodingStrategy = .iso8601
        guard let data = try? Data(contentsOf: url),
              let manifest = try? decoder.decode(Self.self, from: data),
              manifest.effectiveFromUtc < manifest.effectiveUntilUtc else { return nil }
        return manifest
    }

    func airspace(in directory: URL) -> InstalledAeroPack? {
        let tile = directory.appendingPathComponent("airspace.pmtiles")
        guard let info = airspacePmtiles, FileManager.default.fileExists(atPath: tile.path) else { return nil }
        var pack = InstalledAeroPack(
            authority: .faaNasrAirspace, airacCode: airacCode,
            effectiveDate: effectiveDate, expiresDate: expiresDate,
            effectiveFromUtc: effectiveFromUtc, effectiveUntilUtc: effectiveUntilUtc,
            sha256Hex: info.sha256Hex, sizeBytes: info.sizeBytes, minZoom: info.minZoom,
            maxZoom: info.maxZoom, bounds: info.bounds, filePath: tile.path, isBundledSeed: true,
            correction: correction
        )
        pack.rebuiltFromSha256Hex = info.rebuiltFromSha256Hex
        return pack
    }

    func waypoints(in directory: URL) -> InstalledAeroPack? {
        let url = directory.appendingPathComponent("nasr_waypoints.bin")
        guard let attrs = try? FileManager.default.attributesOfItem(atPath: url.path) else { return nil }
        return InstalledAeroPack(
            authority: .faaNasrWaypoints, airacCode: airacCode,
            effectiveDate: effectiveDate, expiresDate: expiresDate,
            effectiveFromUtc: effectiveFromUtc, effectiveUntilUtc: effectiveUntilUtc,
            sha256Hex: upstreamNasr?.sha256Hex ?? "", sizeBytes: (attrs[.size] as? NSNumber)?.int64Value ?? 0,
            minZoom: 0, maxZoom: 16, bounds: [-180.0, -14.58, 180.0, 82.0],
            filePath: url.path, isBundledSeed: true
        )
    }
}

extension AeroDataPackStore {
    /// Resolve each archive beside its own manifest. An airspace prefetch cannot extend waypoint validity.
    static func bundledNasrPacks(manifestURL: URL) -> [InstalledAeroPack] {
        guard let edition = NasrManifest.load(from: manifestURL) else { return [] }
        let root = manifestURL.deletingLastPathComponent()
        var packs = [edition.airspace(in: root), edition.waypoints(in: root)].compactMap { $0 }
        let directory = root.appendingPathComponent("nasr-next", isDirectory: true)
        if let next = NasrManifest.load(from: directory.appendingPathComponent(manifestURL.lastPathComponent)),
           next.effectiveFromUtc == edition.effectiveUntilUtc,
           let airspace = next.airspace(in: directory) {
            packs.append(airspace)
        }
        return packs
    }
}
