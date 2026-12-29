import Foundation
import os
@testable import FlightDeckKit

/// A tile of the web map.
struct Tile: Hashable {
    let z: Int
    let x: Int
    let y: Int

    /// Every tile of `zooms`.
    static func all(_ zooms: ClosedRange<Int>) -> [Tile] {
        zooms.flatMap { z in (0..<(1 << z)).flatMap { x in (0..<(1 << z)).map { Tile(z: z, x: x, y: $0) } } }
    }
}

/// Makes small tile archives (PMTiles v3, nothing packed, WebP).
enum TestArchive {
    static func make(_ tiles: [Tile], zooms: ClosedRange<Int>, picture: (Tile) -> Data) -> Data {
        let entries = tiles.map { (id: PmtilesArchiveReader.zxyToTileId(z: $0.z, x: $0.x, y: $0.y), data: picture($0)) }
            .sorted { $0.id < $1.id }
        var directory = varint(UInt64(entries.count))
        var last: UInt64 = 0
        for entry in entries {
            directory += varint(entry.id - last)
            last = entry.id
        }
        for _ in entries { directory += varint(1) }
        for entry in entries { directory += varint(UInt64(entry.data.count)) }
        var offset: UInt64 = 0
        for entry in entries {
            directory += varint(offset + 1)
            offset += UInt64(entry.data.count)
        }
        var header = Data("PMTiles\u{3}".utf8)
        let tilesAt = UInt64(127 + directory.count)
        let count = UInt64(entries.count)
        for number in [127, UInt64(directory.count), tilesAt, 0, tilesAt, 0, tilesAt, offset, count, count, count] {
            header += withUnsafeBytes(of: number.littleEndian) { Data($0) }
        }
        header += [1, 1, 1, 4, UInt8(zooms.lowerBound), UInt8(zooms.upperBound)]
        header += Data(count: 127 - header.count)
        return entries.reduce(into: header + directory) { $0 += $1.data }
    }

    private static func varint(_ value: UInt64) -> Data {
        var rest = value
        var bytes = Data()
        while rest > 0x7F {
            bytes.append(UInt8(rest & 0x7F) | 0x80)
            rest >>= 7
        }
        bytes.append(UInt8(rest))
        return bytes
    }
}

/// Answers requests one after the other with what a test has laid out.
final class RangeServer: URLProtocol {
    struct Answer: Sendable {
        let status: Int
        let headers: [String: String]
        let body: Data
    }

    static let answers = OSAllocatedUnfairLock<[Answer]>(initialState: [])
    /// The `Range` of every request since the answers were laid out.
    static let asked = OSAllocatedUnfairLock<[String]>(initialState: [])

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}

    override func startLoading() {
        let range = request.value(forHTTPHeaderField: "Range") ?? ""
        Self.asked.withLock { $0.append(range) }
        let answer = Self.answers.withLock { $0.isEmpty ? nil : $0.removeFirst() }
        guard let answer, let url = request.url, let response = HTTPURLResponse(
            url: url, statusCode: answer.status, httpVersion: "HTTP/1.1", headerFields: answer.headers
        ) else {
            client?.urlProtocol(self, didFailWithError: URLError(.cannotConnectToHost))
            return
        }
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: answer.body)
        client?.urlProtocolDidFinishLoading(self)
    }
}
