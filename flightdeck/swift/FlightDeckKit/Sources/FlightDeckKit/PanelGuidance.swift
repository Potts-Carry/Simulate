import Foundation
import flightdeck_ffiFFI

/// Decoded navigation overlay. Rust supplies the course, direction and complete display line.
public struct PanelGuidanceSummary: Equatable, Sendable, Decodable {
    public enum Kind: String, Decodable, Sendable {
        case none, leg, obs
        case directTo = "direct_to"
    }

    public struct Point: Equatable, Sendable, Decodable {
        public let ident: String
        public let lat: Double
        public let lon: Double
        public let hasCoords: Bool
    }

    public var paused = false
    public var stale = false
    public var label: String?
    public var obs: Course?
    public var hold: Hold?
    public var kind: Kind = .none
    public var from: Point?
    public var origin: Point?
    public var to: Point?
    public var fix: Point?
    public var courseTrueDeg: Double?
    public var courseMagDeg: Double?
    public var isFrom: Bool?
    public var text: String?

    public init() {}
}

/// A route change and the indices of the local values to retain, in wire order.
struct PanelSyncDecision: Decodable {
    enum Action: String, Decodable {
        case waiting, choice, kept, retry, confirmed, clear, empty, keep, activate, seed
        case load = "import"
        case emptyAirborne = "empty_airborne"
    }

    let action: Action
    let paused: Bool?
    let index: Int?
    let matches: [Int?]?
    struct Label: Decodable {
        let ident: String
        let name: String
    }

    let panels: [Int?]?
    let sources: [Int?]?
    let localAltitude: [Bool]?
    let aside: [Int]?
    let gaps: [Int]?
    let labels: [Label?]?
    let available: Bool?
    let warning: String?
    let same: Bool?
    let difference: String?
    enum Failure: String, Decodable { case disconnected, unaccepted, invalid }
    let failure: Failure?
}

extension FlightDeckController {
    func panelDecision(
        local: [FlightPlanWaypoint],
        history: [FlightPlanWaypoint],
        manual: Bool,
        automatic: Bool,
        lookup: FlightPlanWaypoint? = nil,
        holdRow: PanelGuidanceSummary.Point? = nil,
        sequenceAt: FlightPlanWaypoint? = nil,
        resolved: [FlightPlanWaypoint] = [],
        options: [String: Any] = [:]
    ) -> PanelSyncDecision? {
        func point(_ wp: FlightPlanWaypoint) -> [String: Any] {
            ["ident": wp.ident, "lat": wp.latitudeDeg, "lon": wp.longitudeDeg, "coordinate": wp.kind == .coordinate,
             "assigned": wp.altitudeConstraint.isAssigned || !wp.altitudeConstraintTag.isEmpty]
        }
        var request: [String: Any] = [
            "local": local.map(point), "history": history.map(point),
            "now_ms": RecordingInstant.sessionNowMs, "manual": manual, "automatic": automatic,
        ]
        request.merge(options) { _, value in value }
        if !resolved.isEmpty { request["resolved"] = resolved.map(point) }
        if let fix = holdRow {
            request["hold_row"] = ["ident": fix.ident, "lat": fix.lat, "lon": fix.lon] as [String: Any]
        }
        if let sequenceAt { request["sequence_at"] = point(sequenceAt) }
        if let lookup { request["lookup"] = point(lookup) }
        guard let data = try? JSONSerialization.data(withJSONObject: request) else { return nil }
        let result = sessionHandle.withSession { session in
            data.withUnsafeBytes { bytes in
                let ptr = bytes.bindMemory(to: UInt8.self).baseAddress
                return FlightPlanRustBridge.takeBuffer(flightdeck_session_panel_sync_json(session, ptr, data.count))
            }
        }
        guard let result else { return nil }
        return try? JSONDecoder().decode(PanelSyncDecision.self, from: result)
    }
}
