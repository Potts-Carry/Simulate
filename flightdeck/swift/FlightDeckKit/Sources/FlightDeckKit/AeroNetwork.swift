import Foundation
import Network

/// The connection, as downloads see it.
public struct AeroNetwork: Equatable, Sendable {
    /// Whether there is one.
    public let isReachable: Bool
    /// Whether every byte costs the user something: cellular, a phone's hotspot, or Low Data Mode.
    public let isMetered: Bool

    public init(isReachable: Bool, isMetered: Bool) {
        self.isReachable = isReachable
        self.isMetered = isMetered
    }

    /// The connection now, and again whenever it changes.
    public static func changes() -> AsyncStream<AeroNetwork> {
        AsyncStream(bufferingPolicy: .bufferingNewest(1)) { continuation in
            let monitor = NWPathMonitor()
            monitor.pathUpdateHandler = { path in
                continuation.yield(AeroNetwork(
                    isReachable: path.status == .satisfied,
                    isMetered: path.isExpensive || path.isConstrained
                ))
            }
            continuation.onTermination = { _ in monitor.cancel() }
            monitor.start(queue: DispatchQueue(label: "systems.sokoly.efb.downloads.network", qos: .utility))
        }
    }
}

/// Why something is transferred, which decides over what it may go.
public enum AeroTransferCause: Sendable {
    /// The app fetches it by itself, so it waits for a connection that costs nothing.
    case automatic
    /// The pilot wants it now, over any connection.
    case asked

    /// How a transfer for this cause connects.
    func configuration(requestTimeout: TimeInterval = 30) -> URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = requestTimeout
        configuration.timeoutIntervalForResource = 3600
        // The system refuses the request itself, so it also holds when Wi-Fi is lost in between.
        configuration.allowsExpensiveNetworkAccess = self == .asked
        configuration.allowsConstrainedNetworkAccess = self == .asked
        return configuration
    }

    /// Whether `error` says that a transfer was not allowed over the connection there is.
    static func isHeldBack(_ error: any Error) -> Bool {
        (error as? URLError)?.networkUnavailableReason != nil
    }
}
