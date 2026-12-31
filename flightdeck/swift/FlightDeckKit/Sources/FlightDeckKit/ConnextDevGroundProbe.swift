import Foundation
import Observation

/// Read-only wire probe packet builder for staging/dev diagnostics.
///
/// Emits strictly `kind = 0x02` control poll and subscribe+poll records and blocks
/// session-control/auth channels (`svc == 0x00 && sub == 0x0000`) and the flight-plan
/// write slot (`svc == 0x50 && src == 0x01`).
public enum ConnextDevProbeWire {
    /// Channel tuple alias.
    public typealias ChannelTuple = ConnextDevWireLogger.ChannelTuple

    /// Strategy used when probing a capability group.
    public enum ProbeMode: Equatable, Sendable {
        /// Sends a single subscribe+poll control record for the group.
        case subscribeThenPoll
        /// Sends individual polls first, then chunked subscribe+poll control records.
        case pollThenSubscribeChunked(chunkSize: Int)
        /// Sends individual read-only polls only (no subscription state changes).
        case pollOnly
    }

    /// Prioritized capability probe group.
    public struct ProbeGroup: Identifiable, Equatable, Sendable {
        /// Stable identifier used in `# MARKER` annotations.
        public let id: String
        /// Short human-readable title shown in the dev UI.
        public let title: String
        /// Tuples probed in this group.
        public let tuples: [ChannelTuple]
        /// Optional subscription parameter byte used with `subscribeThenPoll` / `pollThenSubscribeChunked`.
        public let subscribeParam: UInt8?
        /// Wire send strategy.
        public let mode: ProbeMode

        /// Creates a probe group.
        public init(
            id: String,
            title: String,
            tuples: [ChannelTuple],
            subscribeParam: UInt8?,
            mode: ProbeMode
        ) {
            self.id = id
            self.title = title
            self.tuples = tuples
            self.subscribeParam = subscribeParam
            self.mode = mode
        }
    }

    /// Returns `true` only if `tuple` is safe for read-only control polling/subscribing.
    public static func isAllowedReadOnlyProbe(_ tuple: ChannelTuple) -> Bool {
        switch tuple.id {
        case 0x1008, 0x1010...0x1019, 0x2101, 0x2001, 0x2003, 0x2005: return false
        default: break
        }
        if tuple.svc == 0x00 && tuple.sub == 0x0000 {
            return false
        }
        if tuple.svc == 0x50 && tuple.src == 0x01 {
            return false
        }
        return true
    }

    // Only the poll operation has no persistent side effects. Reject subscriptions,
    // baseline channels, extra trailing records and unrecognised control formats.
    static func canSend(_ packet: [UInt8], allowed: Bool) -> Bool {
        guard allowed, packet.count == 13 else { return false }
        let key = ChannelTuple(src: packet[9], svc: packet[10], sub: UInt16(packet[11]) | UInt16(packet[12]) << 8)
        return !ConnextDevWireLogger.baselineChannels.contains(key) && encodeControlPoll(key) == packet
    }

    /// Encodes a single 13-byte `kind = 0x02` control poll frame for `tuple`.
    ///
    /// Format: `[0x01, 0x0D, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x01, src, svc, subLo, subHi]`.
    public static func encodeControlPoll(_ tuple: ChannelTuple) -> [UInt8]? {
        guard isAllowedReadOnlyProbe(tuple) else { return nil }
        return [
            0x01, 0x0D, 0x00, 0x02,
            0x00, 0x00, 0x00, 0x00,
            0x01,
            tuple.src,
            tuple.svc,
            UInt8(tuple.sub & 0xFF),
            UInt8((tuple.sub >> 8) & 0xFF),
        ]
    }

    /// Encodes a `kind = 0x02` control subscribe+poll frame matching the registration wire layout.
    ///
    /// Per tuple (12 bytes): `[0x00, src, svc, subLo, subHi, 0x01, param, 0x01, src, svc, subLo, subHi]`.
    public static func encodeControlSubscribeAndPoll(
        _ tuples: [ChannelTuple],
        param: UInt8
    ) -> [UInt8]? {
        let allowed = tuples.filter(isAllowedReadOnlyProbe)
        guard !allowed.isEmpty else { return nil }
        let totalLen = 8 + allowed.count * 12
        guard totalLen <= 4_096 else { return nil }
        var frame: [UInt8] = [
            0x01,
            UInt8(totalLen & 0xFF),
            UInt8((totalLen >> 8) & 0xFF),
            0x02,
            0x00, 0x00, 0x00, 0x00,
        ]
        frame.reserveCapacity(totalLen)
        for tuple in allowed {
            let subLo = UInt8(tuple.sub & 0xFF)
            let subHi = UInt8((tuple.sub >> 8) & 0xFF)
            frame.append(contentsOf: [
                0x00, tuple.src, tuple.svc, subLo, subHi,
                0x01, param,
                0x01, tuple.src, tuple.svc, subLo, subHi,
            ])
        }
        return frame
    }

    /// Encodes all ordered read-only wire frames for a probe group.
    public static func encodePackets(for group: ProbeGroup) -> [[UInt8]] {
        let allowed = group.tuples.filter(isAllowedReadOnlyProbe)
        guard !allowed.isEmpty else { return [] }
        switch group.mode {
        case .subscribeThenPoll:
            if let param = group.subscribeParam,
               let subFrame = encodeControlSubscribeAndPoll(allowed, param: param) {
                return [subFrame] + allowed.compactMap(encodeControlPoll)
            }
            return allowed.compactMap(encodeControlPoll)

        case let .pollThenSubscribeChunked(chunkSize):
            var frames = allowed.compactMap(encodeControlPoll)
            if let param = group.subscribeParam {
                let step = max(chunkSize, 1)
                var idx = 0
                while idx < allowed.count {
                    let end = min(idx + step, allowed.count)
                    if let chunkFrame = encodeControlSubscribeAndPoll(Array(allowed[idx..<end]), param: param) {
                        frames.append(chunkFrame)
                    }
                    idx = end
                }
            }
            return frames

        case .pollOnly:
            return allowed.compactMap(encodeControlPoll)
        }
    }

    /// One-shot polls only. A cancelled sweep can never leave a subscription active.
    public static let defaultUnsubscribedGroups: [ProbeGroup] = [
        ProbeGroup(
            id: "air-data",
            title: "Air data & baro extras (0x2201, 0x2203)",
            tuples: [
                ChannelTuple(id: 0x2201, sub: 0x0000),
                ChannelTuple(id: 0x2203, sub: 0x0000),
            ],
            subscribeParam: nil,
            mode: .pollOnly
        ),
        ProbeGroup(
            id: "surv-fpl",
            title: "Traffic & FPL extras (0x3000, 0x5004)",
            tuples: [
                ChannelTuple(id: 0x3000, sub: 0x0000),
                ChannelTuple(id: 0x5004, sub: 0x1000),
            ],
            subscribeParam: nil,
            mode: .pollOnly
        ),
        ProbeGroup(
            id: "device-info",
            title: "Avionics info (0x1006, 0x1007, 0x100A)",
            tuples: [
                ChannelTuple(id: 0x1006, sub: 0x0000),
                ChannelTuple(id: 0x1007, sub: 0x0000),
                ChannelTuple(id: 0x100A, sub: 0x0000),
            ],
            subscribeParam: nil,
            mode: .pollOnly
        ),
        ProbeGroup(
            id: "sub-2000",
            title: "Subtype 0x2000 block (0x0000–0x00B1)",
            tuples: [
                ChannelTuple(id: 0x0000, sub: 0x2000),
                ChannelTuple(id: 0x0010, sub: 0x2000),
                ChannelTuple(id: 0x0011, sub: 0x2000),
                ChannelTuple(id: 0x0020, sub: 0x2000),
                ChannelTuple(id: 0x0030, sub: 0x2000),
                ChannelTuple(id: 0x0040, sub: 0x2000),
                ChannelTuple(id: 0x0050, sub: 0x2000),
                ChannelTuple(id: 0x0060, sub: 0x2000),
                ChannelTuple(id: 0x0070, sub: 0x2000),
                ChannelTuple(id: 0x0080, sub: 0x2000),
                ChannelTuple(id: 0x0090, sub: 0x2000),
                ChannelTuple(id: 0x00A0, sub: 0x2000),
                ChannelTuple(id: 0x00B0, sub: 0x2000),
                ChannelTuple(id: 0x00B1, sub: 0x2000),
            ],
            subscribeParam: nil,
            mode: .pollOnly
        ),
    ]

    /// Returns the prioritized probe groups, appending any extra unsubscribed safe tuples advertised by the panel.
    public static func probeGroups(advertisedCaps: [ChannelTuple]) -> [ProbeGroup] {
        var groups = defaultUnsubscribedGroups
        var covered = Set(ConnextDevWireLogger.baselineChannels)
        for group in groups {
            covered.formUnion(group.tuples)
        }
        var extras: [ChannelTuple] = []
        for tuple in advertisedCaps where !covered.contains(tuple) && isAllowedReadOnlyProbe(tuple) {
            covered.insert(tuple)
            extras.append(tuple)
        }
        if !extras.isEmpty {
            extras.sort()
            groups.append(
                ProbeGroup(
                    id: "extra-caps",
                    title: "Additional advertised channels (\(extras.count))",
                    tuples: extras,
                    subscribeParam: nil,
                    mode: .pollOnly
                )
            )
        }
        return groups
    }
}

/// Dev/staging-gated coordinator for automated read-only channel sweeps and guided cockpit checks.
///
/// Strictly no-op when `controller.connextDevLogger.isEnabled` is `false` (all production builds).
@MainActor
@Observable
public final class ConnextDevGroundProbeRunner {
    /// Lifecycle status of a single guided cockpit step.
    public enum StepStatus: Equatable, Sendable {
        /// Not yet started.
        case pending
        /// Active — waiting for cockpit action and user confirmation.
        case inProgress
        /// Completed.
        case completed
    }

    /// Guided ground-test step displayed in the staging UI.
    public struct GuidedStep: Identifiable, Equatable, Sendable {
        /// Stable identifier used in `# MARKER` annotations.
        public let id: String
        /// 1-based step number.
        public let number: Int
        /// Short title.
        public let title: String
        /// Plain-language cockpit instruction.
        public let cockpitInstruction: String
        /// Current step status.
        public var status: StepStatus = .pending
        /// Human-readable summary recorded when the step finishes.
        public var resultSummary: String = ""
    }

    /// Per-group result from the automated capability sweep.
    public struct GroupSweepResult: Identifiable, Equatable, Sendable {
        /// Group identifier.
        public let id: String
        /// Group display title.
        public let title: String
        /// Number of control packets transmitted for this group.
        public let packetsSent: Int
        /// Newly observed non-baseline channels during this group's window.
        public let newChannels: [ConnextDevWireLogger.ObservedChannel]
        /// Existing non-baseline channels whose payload changed during this group's window.
        public let changedChannels: [ConnextDevWireLogger.ObservedChannel]
        /// Short single-line summary.
        public var summary: String {
            if !newChannels.isEmpty {
                let list = newChannels.map { "\($0.tuple.key) (\($0.lastLen) B)" }.joined(separator: ", ")
                return "Responded: \(list)"
            }
            if !changedChannels.isEmpty {
                let list = changedChannels.map { "\($0.tuple.key) (\($0.lastLen) B)" }.joined(separator: ", ")
                return "Updated: \(list)"
            }
            return "No new responses"
        }
    }

    private static let packetPaceNs: UInt64 = 200_000_000
    private static let groupListenNs: UInt64 = 1_500_000_000

    /// Whether the automated capability sweep is currently transmitting/listening.
    public private(set) var isRunningAutoSweep: Bool = false
    /// Live progress message shown while the sweep runs or after it finishes.
    public private(set) var sweepProgressText: String = ""
    /// Completed per-group sweep results.
    public private(set) var groupSummaries: [GroupSweepResult] = []
    /// Guided cockpit test checklist (persists while navigating between tabs).
    public private(set) var steps: [GuidedStep] = ConnextDevGroundProbeRunner.makeDefaultSteps()
    /// Brief confirmation text for the most recent quick marker tap.
    public private(set) var lastQuickMarkerText: String = ""

    @ObservationIgnored private var sweepTask: Task<Void, Never>?
    @ObservationIgnored private var stepSnapshots: [String: ConnextDevWireLogger.ProbeWindowSnapshot] = [:]

    /// Creates a new idle probe runner.
    public init() {}

    /// Runs a paced, cancellable read-only sweep over all unsubscribed capabilities.
    public func runAutoCapsSweep(controller: FlightDeckController) {
        let logger = controller.connextDevLogger
        guard controller.canProbePanel, !isRunningAutoSweep else { return }
        isRunningAutoSweep = true
        groupSummaries = []
        let groups = ConnextDevProbeWire.probeGroups(advertisedCaps: logger.advertisedCaps)
        sweepProgressText = "Starting \(groups.count) groups..."

        sweepTask = Task { @MainActor [weak self, weak controller] in
            guard let self, let controller else { return }
            let logger = controller.connextDevLogger
            logger.recordMarker("PROBE_SWEEP_START", detail: "groups=\(groups.count)")
            var totalDiscovered = 0
            for (index, group) in groups.enumerated() {
                if Task.isCancelled { break }
                self.sweepProgressText = "Group \(index + 1)/\(groups.count): \(group.title)"
                let snap = logger.captureProbeWindowSnapshot()
                logger.recordMarker("PROBE_GROUP_START", detail: group.id)
                let packets = ConnextDevProbeWire.encodePackets(for: group)
                for pkt in packets {
                    if Task.isCancelled { break }
                    guard controller.sendDevProbePackets([pkt]) else { return }
                    try? await Task.sleep(nanoseconds: Self.packetPaceNs)
                }
                if Task.isCancelled { break }
                self.sweepProgressText = "Listening \(index + 1)/\(groups.count): \(group.title)"
                try? await Task.sleep(nanoseconds: Self.groupListenNs)
                if Task.isCancelled { break }

                let diff = logger.diffSince(snap)
                totalDiscovered += diff.newChannels.count
                let result = GroupSweepResult(
                    id: group.id,
                    title: group.title,
                    packetsSent: packets.count,
                    newChannels: diff.newChannels,
                    changedChannels: diff.changedChannels
                )
                self.groupSummaries.append(result)
                logger.recordMarker(
                    "PROBE_GROUP_END",
                    detail: "\(group.id) new=\(diff.newChannels.count) changed=\(diff.changedChannels.count)"
                )
                logger.refreshObservedChannels()
                logger.flushRawCapture()
            }

            guard !Task.isCancelled else { return }
            self.isRunningAutoSweep = false
            self.sweepTask = nil
            let summary = totalDiscovered > 0
                ? "Found \(totalDiscovered) new channel\(totalDiscovered == 1 ? "" : "s")"
                : "No new channels answered"
            self.sweepProgressText = "Sweep complete — \(summary)."
            logger.recordMarker("PROBE_SWEEP_END", detail: "new_total=\(totalDiscovered)")
            logger.flushRawCapture()
        }
    }

    /// Cancels an active automated sweep and writes a stop marker.
    public func stopAutoSweep(controller: FlightDeckController? = nil) {
        guard isRunningAutoSweep || sweepTask != nil else { return }
        sweepTask?.cancel()
        sweepTask = nil
        isRunningAutoSweep = false
        sweepProgressText = "Sweep stopped."
        controller?.connextDevLogger.recordMarker("PROBE_STOPPED")
    }

    /// Marks a guided step as active and records its `STEP_START` marker.
    public func startStep(id: String, controller: FlightDeckController) {
        guard controller.canProbePanel else { return }
        begin(id: id, logger: controller.connextDevLogger)
    }

    func begin(id: String, logger: ConnextDevWireLogger) {
        guard logger.isEnabled, steps.contains(where: { $0.id == id && $0.status != .inProgress }) else { return }
        stepSnapshots[id] = logger.captureProbeWindowSnapshot()
        setStepStatus(id: id, status: .inProgress, summary: "Recording...")
        logger.recordMarker("STEP_START", detail: id)
    }

    /// Encode a complete before-and-after reading in a single marker.
    public static func constraintValue(before: String, after: String) -> String? {
        let first = before.trimmingCharacters(in: .whitespacesAndNewlines)
        let last = after.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !first.isEmpty, !last.isEmpty, !first.contains("->"), !last.contains("->") else { return nil }
        return "\(first)->\(last)"
    }

    /// Finish a ramp check with the value actually entered by the pilot.
    public func finishStep(id: String, value: String, controller: FlightDeckController) {
        guard controller.canProbePanel else { return }
        complete(id: id, value: value, logger: controller.connextDevLogger)
    }

    func complete(id: String, value: String, logger: ConnextDevWireLogger) {
        let entered = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard logger.isEnabled, !entered.isEmpty, let snap = stepSnapshots.removeValue(forKey: id) else { return }
        let diff = logger.diffSince(snap)
        var parts: [String] = []
        if !diff.newChannels.isEmpty {
            parts.append("New: \(diff.newChannels.map { "\($0.tuple.key) (\($0.lastLen) B)" }.joined(separator: ", "))")
        }
        if !diff.changedChannels.isEmpty {
            parts.append("Changed: \(diff.changedChannels.map { $0.tuple.key }.joined(separator: ", "))")
        }
        let summary = parts.isEmpty ? "No new channels" : parts.joined(separator: " · ")
        setStepStatus(id: id, status: .completed, summary: summary)
        logger.recordMarker("STEP_END", detail: "\(id) value=\(entered)")
        logger.refreshObservedChannels()
        logger.flushRawCapture()
    }

    /// Drops a one-tap timestamped note marker into both the log and raw TSV capture.
    public func addQuickNote(_ text: String, controller: FlightDeckController) {
        let logger = controller.connextDevLogger
        guard controller.canProbePanel else { return }
        let cleaned = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleaned.isEmpty else { return }
        logger.recordMarker("NOTE", detail: cleaned)
        lastQuickMarkerText = "Marked: \(cleaned)"
    }

    /// Resets guided step statuses without deleting saved captures.
    public func resetSteps() {
        stepSnapshots.removeAll()
        steps = Self.makeDefaultSteps()
    }

    private func setStepStatus(id: String, status: StepStatus, summary: String) {
        guard let idx = steps.firstIndex(where: { $0.id == id }) else { return }
        steps[idx].status = status
        steps[idx].resultSummary = summary
    }

    private static func makeDefaultSteps() -> [GuidedStep] {
        let checks = [
            ("obs-vor", "OBS to a VOR", "Select a VOR, turn OBS and enter the dialed course in degrees."),
            ("obs-fix", "OBS to a distant fix", "Select a fix over 100 NM away, turn OBS and enter the dialed course in degrees."),
            ("hold-left", "Left turns", "Load a left-turn hold. Enter the inbound course."),
            ("hold-nm", "Distance legs", "Load a hold with distance legs. Enter the length in NM."),
            ("hold-altitude", "Hold altitude", "Load a hold with an altitude. Enter the altitude in feet."),
            ("constraint", "Resend after a constraint", "Enter the constraint before sending. Resend the route and enter the new reading, or none if it disappeared."),
            ("send-wait", "Wait after sending", "Send the route. Wait 60 seconds before accepting it. Enter what changed."),
            ("restart", "Restart the GTN", "Restart the GTN. When it reconnects, enter what changed.")
        ]
        return checks.enumerated().map { index, item in
            GuidedStep(id: item.0, number: index + 1, title: item.1, cockpitInstruction: item.2)
        }
    }
}
