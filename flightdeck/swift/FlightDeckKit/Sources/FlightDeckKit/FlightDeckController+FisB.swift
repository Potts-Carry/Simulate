import Foundation
import flightdeck_ffiFFI

/// Live product inventory, separate from the coverage of downloaded NOTAMs.
public struct FisBReception: Decodable, Equatable, Sendable {
    /// One product and the reasons any of its reports could not be used.
    public struct Product: Decodable, Equatable, Identifiable, Sendable {
        public let id: UInt16
        public let label: String
        public let detail: String
        public let reasons: [String]
    }

    public let products: [Product]
    public let errors: [String]
    public let notices: [String]
}

extension FlightDeckController {
    /// Only the open receiver page requests a full inventory.
    public func fisBReception() -> FisBReception? {
        let utc = Int64(Date().timeIntervalSince1970)
        guard let data = takeSessionData({ flightdeck_session_fisb_status_json($0, utc) }) else { return nil }
        return try? JSONDecoder().decode(FisBReception.self, from: data)
    }

    func refreshFisBNotices() {
        guard let revision = sessionHandle.withSession({ flightdeck_session_fisb_revision($0) }),
              revision != lastFisBRevision else { return }
        lastFisBRevision = revision
        refreshCachedNoticeProjections()
    }
}
