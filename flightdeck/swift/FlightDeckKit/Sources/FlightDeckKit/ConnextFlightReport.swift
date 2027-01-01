import Foundation
import flightdeck_ffiFFI

/// Rust's postflight decisions and the original JSON for explicit sharing.
public struct ConnextFlightReport: Sendable {
    public struct Entry: Decodable, Identifiable, Sendable {
        public struct Question: Decodable, Sendable {
            public let id: String
            public let question: String
            public let how: String?
        }
        public enum Group: String, Decodable, Sendable {
            case ramp, settled, flight
            case other = "other-aircraft"
        }
        public struct Step: Decodable, Sendable, Identifiable {
            public let id: String
            public let input: String
            public let active: Bool
            public let value: String
            public let optional: Bool?
            public let comparison: Bool?
            public let needsRetry: Bool?

            private enum CodingKeys: String, CodingKey {
                case id, input, active, value, optional, comparison
                case needsRetry = "needs_retry"
            }
        }
        public let group: Group?
        public let progress: String?
        public let step: Step?
        public struct Verdict: Decodable, Sendable {
            public enum State: String, Decodable, Sendable {
                case contradicted, settled, seen
                case insufficient = "not_enough_data"
                case unseen = "not_seen"
            }
            public let state: State
        }
        public let verdict: Verdict?
        let conflicts: Int?
        var priority: Int {
            if verdict?.state == .contradicted { return 0 }
            if verdict?.state == .insufficient, (conflicts ?? 0) > 0 { return 1 }
            return 2
        }
        public let test: Question
        public let summary: String
        public var id: String { test.id }
    }

    private struct Payload: Decodable {
        struct Flight: Decodable {
            let cut: Bool
            let excluded: Bool?
            let issues: [String]?
        }
        let flights: [Flight]
        let settled: Int
        let swept: Bool?
        let entries: [Entry]
    }

    public let entries: [Entry]
    public let title: String
    public let share: String
    public let cut: Bool
    public let swept: Bool
    /// Unreadable flights in input order, with the reason each was skipped.
    public let exclusions: [String]

    static func decode(_ data: Data) -> Self? {
        guard let result = try? JSONDecoder().decode(Payload.self, from: data),
              let share = String(data: data, encoding: .utf8) else { return nil }
        return Self(
            entries: result.entries.sorted { $0.priority < $1.priority },
            title: "Flight report · \(result.settled) of \(result.entries.count) settled",
            share: share,
            cut: result.flights.contains { $0.cut && $0.excluded != true },
            swept: result.swept == true,
            exclusions: result.flights.enumerated().compactMap { index, flight in
                guard flight.excluded == true else { return nil }
                let reason = flight.issues?.first ?? "Could not read recording"
                return "Flight \(index + 1) excluded · \(reason)"
            }
        )
    }

    static func folders(current: URL?, saved: [URL], all: Bool) -> [URL] {
        let first = current.map { [$0] } ?? []
        return all ? first + saved.filter { $0.path != current?.path } : first
    }

    static func load(folders: [URL], active: Bool, token: UInt64) async -> Self? {
        await Task.detached(priority: .utility) { () -> Self? in
            guard FlightDeckBuildGate.resolveEnvironment() == .staging,
                  let bytes = try? JSONEncoder().encode(folders.map(\.path)),
                  let request = String(data: bytes, encoding: .utf8) else { return nil }
            let data = request.withCString {
                FlightPlanRustBridge.takeBuffer(flightdeck_flight_reports_json($0, active, token))
            }
            return decode(data)
        }.value
    }
}

extension ConnextDevWireLogger {
    func reportPhase(_ phase: String) {
        lastReportPhase = phase
        let allowed = phase == "on_ground" || (phase == "unknown" && !connected)
        guard reportOnGround != allowed else { return }
        reportOnGround = allowed
        if !allowed { cancelReport() }
    }

    private func cancelReport(clear: Bool = true) {
        reportTask?.cancel()
        if let reportGeneration { flightdeck_flight_report_cancel(reportGeneration) }
        reportTask = nil
        reportGeneration = nil
        reportBusy = false
        if clear {
            flightReport = nil
            reportUpdated = nil
            evaluatedFolder = nil
            stepPending = false
            reportFailed = false
        }
    }

    func reportEvent(_ event: String) {
        if event == "takeoff" {
            reportPhase("airborne")
        } else if event == "landing", recordingStarted {
            refreshReport(all: true)
        }
    }

    /// Refresh a synchronized current recording or combine all recordings on the ground.
    public func refreshReport(all: Bool) {
        guard isEnabled, reportOnGround, FlightDeckBuildGate.resolveEnvironment() == .staging else { return }
        cancelReport(clear: false)
        let token = flightdeck_flight_report_begin()
        reportGeneration = token
        reportBusy = true
        reportIncludesSaved = all
        reportTask = Task { [weak self] in
            guard let self else { return }
            await drainRecording()
            guard !Task.isCancelled, reportOnGround else { return }
            let current = rawCaptureFileURL?.deletingLastPathComponent()
            let folders = ConnextFlightReport.folders(current: current, saved: savedFlights, all: all)
            let result = await ConnextFlightReport.load(folders: folders, active: current != nil, token: token)
            guard !Task.isCancelled, reportOnGround, reportGeneration == token else { return }
            if let result {
                flightReport = result
                evaluatedFolder = current
                reportUpdated = Date()
            }
            reportFailed = result == nil
            stepPending = false
            reportBusy = false
            reportTask = nil
            reportGeneration = nil
        }
    }
}
