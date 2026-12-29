import Foundation

/// An archive of tiles, on the device or published.
struct TileArchiveSource: Sendable, Equatable {
    let url: URL
    /// Size of the whole archive.
    let bytes: Int64

    var isHere: Bool { url.isFileURL }
}

/// Reads parts of tile archives.
struct TileArchiveReads: Sendable {
    /// Reads that break off are asked for this often before the whole is given up.
    private static let attempts = 3

    let session: URLSession

    func read(_ source: TileArchiveSource, offset: UInt64, length: UInt64) async throws -> Data {
        guard !source.isHere else { return try Self.readFile(source.url, offset: offset, length: length) }
        var attempt = 1
        while true {
            do {
                return try await fetch(source, offset: offset, length: length)
            } catch {
                try Task.checkCancellation()
                let wait = AeroPackStreamDownloader.rateLimitDelay(for: error)
                guard attempt < Self.attempts, !AeroTransferCause.isHeldBack(error), wait != nil || error is URLError
                else { throw error }
                attempt += 1
                try await Task.sleep(for: .seconds(wait ?? 1))
            }
        }
    }

    private static func readFile(_ file: URL, offset: UInt64, length: UInt64) throws -> Data {
        let handle = try FileHandle(forReadingFrom: file)
        defer { try? handle.close() }
        try handle.seek(toOffset: offset)
        guard let data = try handle.read(upToCount: Int(length)), data.count == Int(length) else {
            throw AreaTerrain.Failure.unreadableArchive
        }
        return data
    }

    private func fetch(_ source: TileArchiveSource, offset: UInt64, length: UInt64) async throws -> Data {
        var request = URLRequest(url: source.url, cachePolicy: .reloadIgnoringLocalCacheData)
        request.setValue("SokolyEFB/0.4 (AeroDataStore)", forHTTPHeaderField: "User-Agent")
        request.setValue("bytes=\(offset)-\(offset + length - 1)", forHTTPHeaderField: "Range")
        // The answer is looked at before its body comes: a server that does not know ranges sends
        // the whole archive, which is gigabytes.
        let (body, response) = try await session.bytes(for: request)
        guard let answer = response as? HTTPURLResponse, Self.isPart(answer, of: source, offset: offset) else {
            body.task.cancel()
            throw Self.refusal(response)
        }
        var bytes: [UInt8] = []
        bytes.reserveCapacity(Int(length))
        for try await byte in body {
            bytes.append(byte)
        }
        guard bytes.count == Int(length) else { throw URLError(.networkConnectionLost) }
        return Data(bytes)
    }

    /// Whether `answer` brings the bytes from `offset` on, out of an archive of the listed size.
    private static func isPart(_ answer: HTTPURLResponse, of source: TileArchiveSource, offset: UInt64) -> Bool {
        guard answer.statusCode == 206, let range = answer.value(forHTTPHeaderField: "Content-Range") else { return false }
        return range.hasPrefix("bytes \(offset)-") && range.hasSuffix("/\(source.bytes)")
    }

    private static func refusal(_ response: URLResponse) -> any Error {
        let answer = response as? HTTPURLResponse
        guard let status = answer?.statusCode, status >= 400 else { return AreaTerrain.Failure.changedArchive }
        return AeroPackStreamDownloader.refusal(status: status, retryAfter: answer?.value(forHTTPHeaderField: "Retry-After"))
    }
}
