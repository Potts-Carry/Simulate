import Foundation
import flightdeck_ffiFFI

/// The same normalized FAA catalog drives chart drawing, point inspection and clock changes.
struct GraphicTfrSnapshot: Decodable, Sendable {
    struct Request: Decodable, Sendable {
        let id: String
        let path: String
    }

    struct Overlay: Decodable, Sendable {
        let geojson: String
        let listed: Int
        let mappedIds: Set<String>
        let timedIds: Set<String>
        let pending: Int
        let nextChange: Int64?
        let checkedAt: Int64
    }

    let catalog: String
    let requests: [Request]
    let overlay: Overlay

    func hits(at utc: Int64, stale: Bool, latitude: Double, longitude: Double) -> [InspectedAirspace] {
        let bytes = catalog.withCString {
            flightdeck_graphic_tfr_hits_json($0, utc, stale, latitude, longitude)
        }
        defer { flightdeck_byte_buffer_free(bytes) }
        guard let ptr = bytes.ptr, bytes.len > 0 else { return [] }
        let data = Data(bytes: ptr, count: bytes.len)
        return (try? JSONDecoder().decode([InspectedAirspace].self, from: data)) ?? []
    }
}

/// This client fetches national graphics. Neither the user's location nor the flight plan leaves the device.
actor GraphicTfrClient {
    typealias Fetch = @Sendable (String) async throws -> String
    private let fetch: Fetch
    private let cacheURL: URL?

    init(fetch: @escaping Fetch, cacheURL: URL?) {
        self.fetch = fetch
        self.cacheURL = cacheURL
    }

    init() {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 30
        config.httpMaximumConnectionsPerHost = 4
        config.httpShouldSetCookies = false
        config.urlCredentialStorage = nil
        let session = URLSession(configuration: config)
        self.fetch = { path in
            guard let url = URL(string: "https://tfr.faa.gov" + path) else { throw URLError(.badURL) }
            let (data, response) = try await session.data(from: url)
            guard let response = response as? HTTPURLResponse, response.statusCode == 200,
                  response.url?.host == "tfr.faa.gov", data.count <= 2_000_000,
                  let text = String(data: data, encoding: .utf8), !text.utf8.contains(0)
            else { throw URLError(.badServerResponse) }
            return text
        }
        self.cacheURL = URL.cachesDirectory.appending(path: "faa-graphic-tfr.json")
    }

    func cached(now: Date, reference: Date, stale: Bool) -> GraphicTfrSnapshot? {
        guard let cacheURL, let data = try? Data(contentsOf: cacheURL),
              let catalog = String(data: data, encoding: .utf8),
              let frame = snapshot(cache: catalog, reference: reference, stale: stale),
              (0...86_400).contains(Int64(now.timeIntervalSince1970) - frame.overlay.checkedAt)
        else { return nil }
        return frame
    }

    func refresh(cache: String, now: Date, reference: Date?) async throws -> GraphicTfrSnapshot {
        let list = try await fetch("/tfrapi/getTfrList")
        try Task.checkCancellation()
        guard let plan = snapshot(cache: cache, reference: reference ?? now, stale: false, index: list, now: now)
        else { throw URLError(.cannotParseResponse) }
        let batch = await download(plan.requests)
        try Task.checkCancellation()
        let encoded = String(decoding: try JSONEncoder().encode(batch), as: UTF8.self)
        guard let frame = snapshot(cache: plan.catalog, reference: reference ?? Date(), stale: false, details: encoded)
        else { throw URLError(.cannotParseResponse) }
        if let cacheURL {
            try? Data(frame.catalog.utf8).write(to: cacheURL, options: .atomic)
        }
        return frame
    }

    private func download(_ requests: [GraphicTfrSnapshot.Request]) async -> [String: String] {
        await withTaskGroup(of: (String, String?).self) { group in
            var results: [String: String] = [:]
            var pending = requests.makeIterator()
            func enqueue(_ request: GraphicTfrSnapshot.Request) {
                group.addTask { [fetch] in
                    (request.id, try? await fetch(request.path))
                }
            }
            for _ in 0..<4 {
                if let request = pending.next() { enqueue(request) }
            }
            for await (id, xml) in group {
                if Task.isCancelled { break }
                results[id] = xml
                if let request = pending.next() { enqueue(request) }
            }
            return results
        }
    }

    func snapshot(
        cache: String, reference: Date, stale: Bool, index: String? = nil,
        now: Date = Date(), details: String? = nil
    ) -> GraphicTfrSnapshot? {
        let checkedAt = Int64(now.timeIntervalSince1970)
        let utc = Int64(reference.timeIntervalSince1970)
        let bytes = cache.withCString { cached in
            if let index {
                return index.withCString { flightdeck_graphic_tfr_json(cached, $0, nil, checkedAt, utc, stale) }
            }
            if let details {
                return details.withCString { flightdeck_graphic_tfr_json(cached, nil, $0, checkedAt, utc, stale) }
            }
            return flightdeck_graphic_tfr_json(cached, nil, nil, checkedAt, utc, stale)
        }
        defer { flightdeck_byte_buffer_free(bytes) }
        guard let ptr = bytes.ptr, bytes.len > 0 else { return nil }
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try? decoder.decode(GraphicTfrSnapshot.self, from: Data(bytes: ptr, count: bytes.len))
    }
}
