import Foundation

/// One product as it was received.
public struct WeatherReceipt: Codable, Equatable, Sendable {
    public let product: PlanningProduct
    /// Source shown to the pilot.
    public let source: String
    /// When the source was asked, which is earlier than now for a cached copy.
    public let fetchedAt: Date
    /// Address the copy came from. Forecast hours keep their address, so it is asked once.
    public let url: String
    /// True when the relay could not reach the source and sent its last copy.
    public let isStale: Bool
}

/// Outcome of asking for one product.
public enum WeatherDelivery: Sendable {
    case received(WeatherReceipt, Data)
    /// The copy already held is the newest there is.
    case alreadyHeld(PlanningProduct)
    case failed(PlanningProduct, reason: String)
}

/// Downloads flight weather. Requests of one product are tried in order; products run in parallel.
struct FlightWeatherLoader: Sendable {
    typealias Transport = @Sendable (URLRequest) async throws -> (Data, URLResponse)

    let transport: Transport
    /// Adds the session token for requests to the relay; `nil` when signed out.
    let authorizer: (any RelayAuthorizationProvider)?

    static let live: Transport = { try await URLSession.shared.data(for: $0) }

    /// Requests from the relay first, then the same product from its government source.
    static func downloads(for query: FlightWeatherQuery) throws -> [WeatherDownload] {
        var official = query
        official.origin = .government
        let fallback = try PlanningBridge.downloads(for: official)
        guard query.origin != .government else { return fallback }
        let preferred = try PlanningBridge.downloads(for: query)
        return zip(preferred, fallback).map { relay, government in
            WeatherDownload(product: relay.product, attempts: relay.attempts + government.attempts)
        }
    }

    /// Delivers each product as soon as it arrives. `heldForecasts` are addresses of forecast
    /// hours already read; their content never changes.
    func load(
        _ downloads: [WeatherDownload],
        heldForecasts: Set<String>,
        deliver: @escaping @Sendable (WeatherDelivery) async -> Void
    ) async {
        await withTaskGroup(of: Void.self) { group in
            for download in downloads {
                group.addTask {
                    let delivery = await load(download, heldForecasts: heldForecasts)
                    guard !Task.isCancelled else { return }
                    await deliver(delivery)
                }
            }
        }
    }

    private func load(_ download: WeatherDownload, heldForecasts: Set<String>) async -> WeatherDelivery {
        var reason = "Nothing to ask for."
        for attempt in download.attempts {
            if download.product == .windsAloft, heldForecasts.contains(attempt.url) {
                return .alreadyHeld(download.product)
            }
            guard let url = URL(string: attempt.url) else { continue }
            do {
                let (data, response) = try await fetch(url, needsSession: attempt.needsSession)
                guard response.statusCode == 200 || response.statusCode == 204 else {
                    reason = Self.explain(status: response.statusCode, source: attempt.source)
                    continue
                }
                // Status 204 says that there are none; an empty 200 only says that something is wrong.
                if data.isEmpty, response.statusCode == 200, Self.coversTheCountry(download.product) {
                    reason = "\(attempt.source) answered without data."
                    continue
                }
                let receipt = WeatherReceipt(
                    product: download.product,
                    source: attempt.source,
                    fetchedAt: Self.fetchTime(of: response),
                    url: attempt.url,
                    isStale: response.value(forHTTPHeaderField: "x-wx-stale") == "1"
                )
                return .received(receipt, data)
            } catch is CancellationError {
                return .failed(download.product, reason: "Cancelled.")
            } catch {
                reason = error.localizedDescription
            }
        }
        return .failed(download.product, reason: reason)
    }

    private func fetch(_ url: URL, needsSession: Bool) async throws -> (Data, HTTPURLResponse) {
        var request = URLRequest(url: url)
        request.timeoutInterval = 20
        request.setValue("FlightPlanning/1.0", forHTTPHeaderField: "User-Agent")
        if needsSession {
            guard let authorizer else { throw URLError(.userAuthenticationRequired) }
            try await authorizer.authorize(&request)
        }
        let (data, response) = try await transport(request)
        guard let http = response as? HTTPURLResponse else { throw URLError(.badServerResponse) }
        return (data, http)
    }

    /// Products asked for without an area, which are practically never empty.
    private static func coversTheCountry(_ product: PlanningProduct) -> Bool {
        switch product {
        case .sigmets, .gairmets, .windsAloft: true
        case .observations, .forecasts, .pilotReports: false
        }
    }

    /// The relay says how old its copy is.
    private static func fetchTime(of response: HTTPURLResponse) -> Date {
        let age = response.value(forHTTPHeaderField: "age").flatMap(Double.init) ?? 0
        return Date().addingTimeInterval(-max(age, 0))
    }

    private static func explain(status: Int, source: String) -> String {
        switch status {
        case 401: "\(source) refused the request."
        // NOMADS refuses forecast hours that are not out yet instead of not finding them.
        case 403, 404: "\(source) has not published this yet."
        case 429: "\(source) is limiting requests."
        default: "\(source) answered with status \(status)."
        }
    }
}
