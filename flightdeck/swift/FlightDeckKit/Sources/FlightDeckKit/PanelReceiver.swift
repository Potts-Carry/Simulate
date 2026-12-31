import Foundation

/// One receiver snapshot, including the panel's last reported equipment.
public struct PanelReceiver: Equatable, Sendable {
    /// Availability and receipt are separate observations.
    public enum State: String, Sendable {
        case notOffered = "not_offered"
        case silent
        case live
    }

    /// The core supplies the label, age and rate on the receiver poll.
    public struct Feature: Identifiable, Equatable, Sendable {
        public let id: String
        public let label: String
        public let state: State
        public let detail: String
        public let ageMs: UInt64?
        public let rateHz: Double?
    }

    /// Counts stay in connection details, away from cockpit notices.
    public struct Issue: Equatable, Sendable, Identifiable {
        public let id: String
        public let count: UInt64
    }

    public let equipment: String?
    public let equipmentStatus: String?
    public let features: [Feature]
    public let issues: [Issue]
    public let linkNotice: String?
    public let silent: Bool
    public let routeControls: Bool

    init(_ object: [String: Any] = [:]) {
        let panel = object["panel_gps"] as? [String: Any] ?? [:]
        equipment = panel["equipment"] as? String
        equipmentStatus = panel["equipment_status"] as? String
        linkNotice = object["panel_link_notice"] as? String
        silent = object["panel_link_silent"] as? Bool ?? false
        routeControls = panel["route_controls"] as? Bool ?? true
        let rows = panel["features"] as? [String: [String: Any]] ?? [:]
        features = rows.compactMap { id, row -> Feature? in
            guard let label = row["label"] as? String, let detail = row["detail"] as? String,
                  let raw = row["state"] as? String, let state = State(rawValue: raw) else { return nil }
            return Feature(
                id: id, label: label, state: state, detail: detail,
                ageMs: (row["age_ms"] as? NSNumber)?.uint64Value, rateHz: (row["rate_hz"] as? NSNumber)?.doubleValue
            )
        }.sorted { $0.id < $1.id }
        let reports = panel["issues"] as? [String: NSNumber] ?? [:]
        let motion = object["panel_motion_issues"] as? [String: NSNumber] ?? [:]
        issues = [reports, motion].flatMap { counts in
            counts.compactMap { reason, value -> Issue? in
                value.uint64Value > 0 ? Issue(id: reason, count: value.uint64Value) : nil
            }
        }.sorted { $0.id < $1.id }
    }
}
