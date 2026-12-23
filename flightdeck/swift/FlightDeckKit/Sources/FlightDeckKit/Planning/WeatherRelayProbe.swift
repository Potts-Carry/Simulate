import Foundation

/// Finds out whether the signed-in user's relay serves weather.
///
/// The relay is preferred where it answers, because it keeps copies while a government source is
/// down. Until then, and whenever it stops answering, requests go to the government sources.
actor WeatherRelayProbe {
    static let shared = WeatherRelayProbe()

    private static let askAgainAfter: TimeInterval = 15 * 60
    private var answer: (baseUrl: String, serves: Bool, at: Date)?

    func origin(for relay: URL?, now: Date = Date()) async -> WeatherOrigin {
        guard let relay else { return .government }
        var baseUrl = relay.absoluteString
        while baseUrl.hasSuffix("/") { baseUrl.removeLast() }
        if let answer, answer.baseUrl == baseUrl, now.timeIntervalSince(answer.at) < Self.askAgainAfter {
            return answer.serves ? .relay(baseUrl: baseUrl) : .government
        }
        let serves = await Self.servesWeather(relay)
        answer = (baseUrl, serves, now)
        return serves ? .relay(baseUrl: baseUrl) : .government
    }

    private static func servesWeather(_ relay: URL) async -> Bool {
        var request = URLRequest(url: relay.appendingPathComponent("v1/wx/healthz"))
        request.timeoutInterval = 5
        request.cachePolicy = .reloadIgnoringLocalCacheData
        guard let (_, response) = try? await URLSession.shared.data(for: request) else { return false }
        return (response as? HTTPURLResponse)?.statusCode == 200
    }
}
