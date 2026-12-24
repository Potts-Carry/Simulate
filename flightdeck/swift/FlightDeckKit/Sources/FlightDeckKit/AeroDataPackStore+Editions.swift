import Foundation
import flightdeck_ffiFFI

/// Why a pack replaced the one its cycle was first published with. The number rises within the
/// cycle, and the pack with the highest number is the valid one.
public struct AeroPackCorrection: Codable, Equatable, Sendable {
    public let number: UInt32
    /// What was wrong in the pack it replaced, for the pilot.
    public let reason: String

    public init(number: UInt32, reason: String) {
        self.number = number
        self.reason = reason
    }

    /// Line for the screens that show the pack.
    public var note: String { "Corrected: \(reason)" }

    /// The correction a product manifest beside a bundled pack names.
    init?(manifest: [String: Any]) {
        guard let object = manifest["correction"] as? [String: Any],
              let number = (object["number"] as? NSNumber)?.uint32Value,
              let reason = object["reason"] as? String else { return nil }
        self.init(number: number, reason: reason)
    }
}

/// `flightdeck-map` decides between the packs of one product and cycle; see `pack_edition.rs`.
struct AeroPackChoice: Decodable, Equatable {
    /// Place of the installed pack to use.
    var installed: Int?
    /// Place of the listed pack to download.
    var fetch: Int?
    /// The lists disagree about the pack under one number.
    var conflict = false

    private struct Request: Encodable {
        struct Installed: Encodable {
            let sha256: [String]
            let correction: UInt32
            let complete: Bool
            let communications: Bool
            let bundled: Bool
            let path: String
        }
        struct Listed: Encodable {
            let sha256: String
            let correction: UInt32
            let live: Bool
        }
        let installed: [Installed]
        let listed: [Listed]
    }

    @MainActor
    init(installed: [InstalledAeroPack], listed: [RemoteAeroManifestEntry], in store: AeroDataPackStore) {
        let request = Request(
            installed: installed.map { pack in
                Request.Installed(
                    sha256: pack.publishedDigests,
                    correction: pack.correction?.number ?? 0,
                    complete: pack.isFullArchive,
                    communications: pack.authority == .faaNasrWaypoints && store.hasWaypointCommunications(pack),
                    bundled: pack.isBundledSeed,
                    path: pack.filePath
                )
            },
            listed: listed.map {
                Request.Listed(sha256: $0.sha256, correction: $0.correction?.number ?? 0, live: $0.isFromLiveList)
            }
        )
        guard let json = try? JSONEncoder().encode(request) else { return }
        let buffer = String(decoding: json, as: UTF8.self).withCString { flightdeck_choose_pack_json($0) }
        defer { flightdeck_byte_buffer_free(buffer) }
        guard let bytes = buffer.ptr, buffer.len > 0,
              let choice = try? JSONDecoder().decode(Self.self, from: Data(bytes: bytes, count: buffer.len))
        else { return }
        self = choice
    }
}

extension InstalledAeroPack {
    /// Digests of the published packs this one stands for. The manifest beside a bundled waypoint
    /// pack gives the digest of its source only, so there are none.
    var publishedDigests: [String] {
        if authority == .faaNasrWaypoints && isBundledSeed { return [] }
        return [sha256Hex, rebuiltFromSha256Hex].compactMap { $0 }.filter { !$0.isEmpty }
    }
}

extension AeroDataPackStore {
    /// The pack to use of several that cover the same cycle.
    func preferredPack(among packs: [InstalledAeroPack]) -> InstalledAeroPack? {
        guard packs.count > 1 else { return packs.first }
        guard let place = AeroPackChoice(installed: packs, listed: [], in: self).installed else { return nil }
        return packs.indices.contains(place) ? packs[place] : nil
    }

    /// Chooses between what can be read here of an edition and `listed`, the entries of the same edition.
    func choosePack(for authority: AeroDataAuthority, listed: [RemoteAeroManifestEntry]) -> AeroPackChoice {
        let here = archives(of: authority, effectiveOn: listed.first?.effectiveOn).filter(isVerifiedArchive)
        return AeroPackChoice(installed: here, listed: listed, in: self)
    }

    private func archives(of authority: AeroDataAuthority, effectiveOn: String?) -> [InstalledAeroPack] {
        installedPacks.filter {
            $0.authority == authority && $0.effectiveDate == effectiveOn && $0.isFullArchive
        }
    }

    /// The listed packs that replace one kept here, of the edition in effect and of the next one.
    /// It goes by the index and opens no archive, since views ask for it whenever they are drawn.
    func listedReplacements(for authority: AeroDataAuthority) -> [RemoteAeroManifestEntry] {
        Self.currentAndNextEditions(entries: availableCycles(for: authority), at: effectiveReferenceUtc)
            .compactMap { edition in
                let here = archives(of: authority, effectiveOn: edition.first?.effectiveOn)
                guard !here.isEmpty,
                      let place = AeroPackChoice(installed: here, listed: edition, in: self).fetch else { return nil }
                return edition[place]
            }
    }

    /// The correction that is published for an edition kept here without it.
    public func pendingCorrection(for authority: AeroDataAuthority) -> AeroPackCorrection? {
        listedReplacements(for: authority).lazy.compactMap(\.correction).first
    }

    /// The entries of the edition in effect at `refUtc`, then those of the next one. Lists that
    /// were written at different times can hold several entries for one edition.
    static func currentAndNextEditions(
        entries: [RemoteAeroManifestEntry],
        at refUtc: Date
    ) -> [[RemoteAeroManifestEntry]] {
        let dated = entries.compactMap { entry -> (entry: RemoteAeroManifestEntry, from: Date, until: Date)? in
            guard let from = resolveEffectiveFrom(entry), let until = resolveEffectiveUntil(entry) else { return nil }
            return (entry, from, until)
        }
        let current = dated.filter { $0.from <= refUtc && refUtc < $0.until }.max { $0.from < $1.from }
        let next = dated.filter { $0.from > refUtc }.min { $0.from < $1.from }
        return [current, next].compactMap(\.self).map { edition in
            dated.filter { $0.entry.effectiveOn == edition.entry.effectiveOn }.map(\.entry)
        }
    }

    /// Where a downloaded pack goes. What reads a pack knows it by its path, so packs of one cycle
    /// with different contents have different folders.
    func packDestination(authority: AeroDataAuthority, effectiveOn: String, sha256Hex: String) -> URL {
        packFolder(authority: authority, edition: "\(effectiveOn)-\(sha256Hex.lowercased().prefix(8))")
            .appendingPathComponent(authority.expectedFileName)
    }

    /// Deletes the files of `replaced` packs that no installed pack uses any more.
    func removeFiles(ofReplaced replaced: [InstalledAeroPack]) {
        let kept = Set(installedPacks.map(\.filePath))
        for pack in replaced where !pack.isBundledSeed && !kept.contains(pack.filePath) {
            try? FileManager.default.removeItem(atPath: pack.filePath)
        }
    }
}
