import Foundation
import flightdeck_ffiFFI

/// A flight whose notices the Rust `NotamCoordinator` dates.
struct NoticeFlightPayload: Encodable, Equatable, Sendable {
    let routeWaypoints: [[Double]]
    let keyAirports: [String]
}

/// Context sent to Rust `NotamCoordinator` `SyncPlanner`.
public struct NoticeSyncContextPayload: Encodable, Equatable, Sendable {
    public let viewportBbox: [Double]?
    public let zoom: Double
    public let ownship: [Double]?
    public let routeWaypoints: [[Double]]
    public let keyAirports: [String]
    public let inspectedFacility: String?
    public let authenticated: Bool
    public let online: Bool
    public let tfrEnabled: Bool
    public let notamsEnabled: Bool
    public let routeRevision: UInt64

    public init(
        viewportBbox: [Double]? = nil,
        zoom: Double = 8.0,
        ownship: [Double]? = nil,
        routeWaypoints: [[Double]] = [],
        keyAirports: [String] = [],
        inspectedFacility: String? = nil,
        authenticated: Bool = false,
        online: Bool = true,
        tfrEnabled: Bool = true,
        notamsEnabled: Bool = true,
        routeRevision: UInt64 = 0
    ) {
        self.viewportBbox = viewportBbox
        self.zoom = zoom
        self.ownship = ownship
        self.routeWaypoints = routeWaypoints
        self.keyAirports = keyAirports
        self.inspectedFacility = inspectedFacility
        self.authenticated = authenticated
        self.online = online
        self.tfrEnabled = tfrEnabled
        self.notamsEnabled = notamsEnabled
        self.routeRevision = routeRevision
    }
}

/// Sync instruction emitted by Rust `SyncPlanner`.
public enum NoticeSyncAction: Decodable, Equatable, Sendable {
    public struct TfrDetailRequest: Decodable, Equatable, Sendable {
        public let id: String
        public let path: String
    }

    case fetchGraphicTfrIndex
    case fetchGraphicTfrDetails(requests: [TfrDetailRequest])
    case fetchNmsLayers(scopeKey: String, sinceUtc: String?, ifNoneMatch: String?)
    case fetchNmsFacility(scopeKey: String, code: String, sinceUtc: String?, ifNoneMatch: String?)
    case fetchNmsCorridor(
        scopeKey: String,
        waypoints: [[Double]],
        widthNm: Double,
        sinceUtc: String?,
        ifNoneMatch: String?
    )
    case fetchNmsPoint(
        scopeKey: String,
        lat: Double,
        lon: Double,
        radiusNm: Double,
        sinceUtc: String?,
        ifNoneMatch: String?
    )

    private enum CodingKeys: String, CodingKey {
        case kind
        case requests
        case scopeKey = "scope_key"
        case sinceUtc = "since_utc"
        case ifNoneMatch = "if_none_match"
        case code
        case waypoints
        case widthNm = "width_nm"
        case lat
        case lon
        case radiusNm = "radius_nm"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let kind = try c.decode(String.self, forKey: .kind)
        switch kind {
        case "fetch_graphic_tfr_index":
            self = .fetchGraphicTfrIndex
        case "fetch_graphic_tfr_details":
            self = .fetchGraphicTfrDetails(
                requests: try c.decode([TfrDetailRequest].self, forKey: .requests)
            )
        case "fetch_nms_layers":
            self = .fetchNmsLayers(
                scopeKey: try c.decode(String.self, forKey: .scopeKey),
                sinceUtc: try c.decodeIfPresent(String.self, forKey: .sinceUtc),
                ifNoneMatch: try c.decodeIfPresent(String.self, forKey: .ifNoneMatch)
            )
        case "fetch_nms_facility":
            self = .fetchNmsFacility(
                scopeKey: try c.decode(String.self, forKey: .scopeKey),
                code: try c.decode(String.self, forKey: .code),
                sinceUtc: try c.decodeIfPresent(String.self, forKey: .sinceUtc),
                ifNoneMatch: try c.decodeIfPresent(String.self, forKey: .ifNoneMatch)
            )
        case "fetch_nms_corridor":
            self = .fetchNmsCorridor(
                scopeKey: try c.decode(String.self, forKey: .scopeKey),
                waypoints: try c.decode([[Double]].self, forKey: .waypoints),
                widthNm: try c.decode(Double.self, forKey: .widthNm),
                sinceUtc: try c.decodeIfPresent(String.self, forKey: .sinceUtc),
                ifNoneMatch: try c.decodeIfPresent(String.self, forKey: .ifNoneMatch)
            )
        case "fetch_nms_point":
            self = .fetchNmsPoint(
                scopeKey: try c.decode(String.self, forKey: .scopeKey),
                lat: try c.decode(Double.self, forKey: .lat),
                lon: try c.decode(Double.self, forKey: .lon),
                radiusNm: try c.decode(Double.self, forKey: .radiusNm),
                sinceUtc: try c.decodeIfPresent(String.self, forKey: .sinceUtc),
                ifNoneMatch: try c.decodeIfPresent(String.self, forKey: .ifNoneMatch)
            )
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .kind,
                in: c,
                debugDescription: "Unknown NoticeSyncAction kind \(kind)"
            )
        }
    }
}

/// Overlay snapshot decoded from `flightdeck_session_notices_tfr_overlay_json`.
public struct NoticeTfrOverlay: Decodable, Equatable, Sendable {
    public let geojson: String
    public let listed: Int
    public let mappedIds: Set<String>
    public let timedIds: Set<String>
    public let pending: Int
    public let nextChange: Int64?
    public let checkedAt: Int64

    enum CodingKeys: String, CodingKey {
        case geojson
        case listed
        case mappedIds = "mapped_ids"
        case timedIds = "timed_ids"
        case pending
        case nextChange = "next_change"
        case checkedAt = "checked_at"
    }
}

/// Unified freshness and health summary decoded from `flightdeck_session_notices_status_json`.
public struct NoticeStatusSummary: Decodable, Equatable, Sendable {
    public let tfrCount: Int
    public let pendingTfrDetails: Int
    public let fusedCount: Int
    public let tombstoneCount: Int
    public let briefingCount: Int
    public let tfrStale: Bool
    public let nmsStale: Bool
    public let tfrAsOfUtcS: Int64?
    public let nmsAsOfUtcS: Int64?
    public let nmsCursorUtc: String?
    public let tfrUpstreamStatus: String
    public let nmsUpstreamStatus: String
    public let nextChangeUtcS: Int64?
}

/// Ingestion summary returned by Rust `NotamCoordinator`.
public struct NoticeDeltaSummary: Decodable, Equatable, Sendable {
    public let ingested: Int
    public let retired: Int
    public let ignoredTombstoned: Int
    public let pruned: Int
    public let nextChangeUtcS: Int64?
    public let removedPdfPaths: [String]
}

/// One airport NOTAM item projected by Rust `NotamCoordinator`.
public struct FacilityNotamEntryModel: Decodable, Identifiable, Equatable, Sendable {
    public let canonicalKey: String
    public let notamId: String
    public let keyword: String
    public let severity: String
    public let effectiveStartUtcS: Int64
    public let effectiveEndUtcS: Int64?
    public let isClosure: Bool
    public let text: String
    public let rawText: String
    public let plainText: String
    public let sources: [String]

    public var id: String { canonicalKey }
}

/// Airport-scoped live NOTAM summary with honest freshness indicators.
public struct FacilityNotamSummaryModel: Decodable, Equatable, Sendable {
    public let facility: String
    public let stale: Bool
    public let asOfUtcS: Int64?
    public let upstreamStatus: String
    public let items: [FacilityNotamEntryModel]
}

/// Live comparison status badge of a retained briefing item against NMS & UTC time.
public enum BriefingItemStatusBadgeKind: String, Decodable, Equatable, Sendable {
    case active
    case updatedByNms = "updated_by_nms"
    case cancelledByNms = "cancelled_by_nms"
    case expired

    /// What happened to the item after the briefing, `nil` while it stands as briefed.
    public var change: String? {
        switch self {
        case .active: nil
        case .updatedByNms: "Changed since the briefing"
        case .cancelledByNms: "Cancelled since the briefing"
        case .expired: "Expired"
        }
    }
}

/// Status badge record matching Rust `BriefingItemBadgeEntry`.
public struct BriefingItemBadgeModel: Decodable, Equatable, Sendable {
    public let itemId: String
    public let canonicalKey: String
    public let status: BriefingItemStatusBadgeKind
    public let detail: String
}

/// Archive payload passed into `flightdeck_session_notices_ingest_briefing_json`.
struct BriefingArchiveUpload: Encodable {
    let briefingId: String
    let routeFingerprint: String
    let pdfPath: String?
    let fetchedUtcS: Int64
    let items: [BriefingAttentionItem]
    let digest: BriefingDigest?

    enum CodingKeys: String, CodingKey {
        case briefingId = "briefing_id"
        case routeFingerprint = "route_fingerprint"
        case pdfPath = "pdf_path"
        case fetchedUtcS = "fetched_utc_s"
        case items
        case digest
    }
}

/// Thin stateless HTTP fetcher for public FAA Graphic TFR feeds (`tfr.faa.gov`).
/// Zero local caching or XML parsing in Swift — all state and `redb` caching lives in Rust.
public actor GraphicTfrTransport {
    public typealias Fetch = @Sendable (String) async throws -> String
    private let fetch: Fetch

    public init(fetch: @escaping Fetch) {
        self.fetch = fetch
    }

    public init() {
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
    }

    public func fetchIndex() async throws -> String {
        try await fetch("/tfrapi/getTfrList")
    }

    public func fetchDetails(_ requests: [NoticeSyncAction.TfrDetailRequest]) async -> [String: String] {
        await withTaskGroup(of: (String, String?).self) { group in
            var results: [String: String] = [:]
            var pending = requests.makeIterator()
            func enqueue(_ req: NoticeSyncAction.TfrDetailRequest) {
                group.addTask { [fetch] in (req.id, try? await fetch(req.path)) }
            }
            for _ in 0..<4 {
                if let req = pending.next() { enqueue(req) }
            }
            for await (id, xml) in group {
                if Task.isCancelled { break }
                results[id] = xml
                if let req = pending.next() { enqueue(req) }
            }
            return results
        }
    }
}

/// Manages Tier-3 Leidos briefing PDF blobs on disk (`Caches/briefings/<id>.pdf`) outside `redb`.
public enum NoticeBriefingDiskStore {
    public static func pdfPath(baseCacheDirectory: URL, briefingId: String) -> String {
        let dir = baseCacheDirectory.appendingPathComponent("briefings", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir.appendingPathComponent("\(briefingId).pdf").path
    }

    public static func savePdf(_ data: Data, at path: String) {
        let url = URL(fileURLWithPath: path)
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? data.write(to: url, options: .atomic)
    }

    public static func removeFiles(at paths: [String]) {
        for p in paths where !p.isEmpty {
            try? FileManager.default.removeItem(atPath: p)
        }
    }
}
