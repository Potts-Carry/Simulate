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
        if tuple.svc == 0x00 && tuple.sub == 0x0000 {
            return false
        }
        if tuple.svc == 0x50 && tuple.src == 0x01 {
            return false
        }
        return true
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

    /// Default 5 prioritized groups covering the 36 unsubscribed Flight Stream 210 capabilities.
    public static let defaultUnsubscribedGroups: [ProbeGroup] = [
        ProbeGroup(
            id: "air-data",
            title: "Air data & baro extras (0x2201, 0x2203)",
            tuples: [
                ChannelTuple(id: 0x2201, sub: 0x0000),
                ChannelTuple(id: 0x2203, sub: 0x0000),
            ],
            subscribeParam: 0x00,
            mode: .subscribeThenPoll
        ),
        ProbeGroup(
            id: "ahrs-gps",
            title: "AHRS & GPS extras (0x2101, 0x2001/03/05)",
            tuples: [
                ChannelTuple(id: 0x2101, sub: 0x0000),
                ChannelTuple(id: 0x2001, sub: 0x0000),
                ChannelTuple(id: 0x2003, sub: 0x0000),
                ChannelTuple(id: 0x2005, sub: 0x0000),
            ],
            subscribeParam: 0x00,
            mode: .subscribeThenPoll
        ),
        ProbeGroup(
            id: "surv-fpl",
            title: "Traffic & FPL extras (0x3000, 0x5004)",
            tuples: [
                ChannelTuple(id: 0x3000, sub: 0x0000),
                ChannelTuple(id: 0x5004, sub: 0x1000),
            ],
            subscribeParam: 0x0A,
            mode: .subscribeThenPoll
        ),
        ProbeGroup(
            id: "device-info",
            title: "Avionics info (0x1006–0x1019)",
            tuples: [
                ChannelTuple(id: 0x1006, sub: 0x0000),
                ChannelTuple(id: 0x1007, sub: 0x0000),
                ChannelTuple(id: 0x1008, sub: 0x0000),
                ChannelTuple(id: 0x100A, sub: 0x0000),
                ChannelTuple(id: 0x1010, sub: 0x0000),
                ChannelTuple(id: 0x1011, sub: 0x0000),
                ChannelTuple(id: 0x1012, sub: 0x0000),
                ChannelTuple(id: 0x1013, sub: 0x0000),
                ChannelTuple(id: 0x1014, sub: 0x0000),
                ChannelTuple(id: 0x1015, sub: 0x0000),
                ChannelTuple(id: 0x1016, sub: 0x0000),
                ChannelTuple(id: 0x1017, sub: 0x0000),
                ChannelTuple(id: 0x1018, sub: 0x0000),
                ChannelTuple(id: 0x1019, sub: 0x0000),
            ],
            subscribeParam: 0x0A,
            mode: .pollThenSubscribeChunked(chunkSize: 4)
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
        /// `true` when executed by the automated sweep rather than manual cockpit action.
        public let isAutomated: Bool
        /// `true` when marked optional.
        public let isOptional: Bool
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
    private static let holdPollDelayNs: UInt64 = 6_000_000_000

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
    @ObservationIgnored private var holdPollTask: Task<Void, Never>?
    @ObservationIgnored private var stepSnapshots: [String: ConnextDevWireLogger.ProbeWindowSnapshot] = [:]

    /// Creates a new idle probe runner.
    public init() {}

    /// Starts a fresh raw capture file, clears step progress, and logs `SESSION_START`.
    public func startCleanTestSession(controller: FlightDeckController) {
        let logger = controller.connextDevLogger
        guard logger.isEnabled else { return }
        stopAutoSweep(controller: controller)
        holdPollTask?.cancel()
        holdPollTask = nil
        if !logger.isRawCaptureEnabled {
            logger.isRawCaptureEnabled = true
        }
        logger.startNewRawCapture()
        resetSteps()
        groupSummaries = []
        sweepProgressText = ""
        lastQuickMarkerText = "Started fresh capture file."
        logger.recordMarker("SESSION_START", detail: "caps=\(logger.advertisedCaps.count)")
    }

    /// Runs a paced, cancellable read-only sweep over all unsubscribed capabilities.
    public func runAutoCapsSweep(controller: FlightDeckController) {
        let logger = controller.connextDevLogger
        guard logger.isEnabled else { return }
        sweepTask?.cancel()
        isRunningAutoSweep = true
        groupSummaries = []
        setStepStatus(id: "auto-caps", status: .inProgress, summary: "Running sweep...")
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
                    controller.sendDevProbePackets([pkt])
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

            let wasCancelled = Task.isCancelled
            self.isRunningAutoSweep = false
            self.sweepTask = nil
            if wasCancelled {
                self.sweepProgressText = "Sweep stopped."
                self.setStepStatus(id: "auto-caps", status: .pending, summary: "Stopped early")
            } else {
                let summary = totalDiscovered > 0
                    ? "Found \(totalDiscovered) new channel\(totalDiscovered == 1 ? "" : "s")"
                    : "No new channels answered"
                self.sweepProgressText = "Sweep complete — \(summary)."
                self.setStepStatus(id: "auto-caps", status: .completed, summary: summary)
                logger.recordMarker("PROBE_SWEEP_END", detail: "new_total=\(totalDiscovered)")
            }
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
        setStepStatus(id: "auto-caps", status: .pending, summary: "Stopped early")
        controller?.connextDevLogger.recordMarker("PROBE_STOPPED")
    }

    /// Marks a guided step as active and records its `STEP_START` marker.
    public func startStep(id: String, controller: FlightDeckController) {
        let logger = controller.connextDevLogger
        guard logger.isEnabled else { return }
        stepSnapshots[id] = logger.captureProbeWindowSnapshot()
        setStepStatus(id: id, status: .inProgress, summary: "Recording...")
        logger.recordMarker("STEP_START", detail: id)

        if id == "committed-hold" {
            holdPollTask?.cancel()
            holdPollTask = Task { @MainActor [weak controller] in
                try? await Task.sleep(nanoseconds: Self.holdPollDelayNs)
                guard let controller, !Task.isCancelled else { return }
                controller.connextDevLogger.recordMarker("AUTO_POLL_HOLD")
                _ = controller.requestPanelFlightPlanPoll()
            }
        }
    }

    /// Marks a guided step complete, computes its channel diff, and writes `STEP_END`.
    public func finishStep(id: String, controller: FlightDeckController) {
        let logger = controller.connextDevLogger
        guard logger.isEnabled else { return }
        if id == "committed-hold" {
            holdPollTask?.cancel()
            holdPollTask = nil
        }
        let summary: String
        if let snap = stepSnapshots.removeValue(forKey: id) {
            let diff = logger.diffSince(snap)
            var parts: [String] = []
            if !diff.newChannels.isEmpty {
                parts.append("New: \(diff.newChannels.map { "\($0.tuple.key) (\($0.lastLen) B)" }.joined(separator: ", "))")
            }
            if !diff.changedChannels.isEmpty {
                parts.append("Changed: \(diff.changedChannels.map { $0.tuple.key }.joined(separator: ", "))")
            }
            summary = parts.isEmpty ? "Captured in raw log (no new channels)" : parts.joined(separator: " · ")
        } else {
            summary = "Marked complete"
        }
        setStepStatus(id: id, status: .completed, summary: summary)
        logger.recordMarker("STEP_END", detail: "\(id) \(summary)")
        logger.refreshObservedChannels()
        logger.flushRawCapture()
    }

    /// Drops a one-tap timestamped note marker into both the log and raw TSV capture.
    public func addQuickNote(_ text: String, controller: FlightDeckController) {
        let logger = controller.connextDevLogger
        guard logger.isEnabled else { return }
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
        [
            GuidedStep(
                id: "auto-caps",
                number: 1,
                title: "Auto-probe 36 unsubscribed channels",
                cockpitInstruction: "Keep avionics powered and the panel connected. Tap Run auto-probe and wait ~15 s while the app polls and subscribes to unsubscribed air-data, AHRS, GPS, avionics-info, traffic, FPL, and 0x2000 channels.",
                isAutomated: true,
                isOptional: false
            ),
            GuidedStep(
                id: "baro-knob",
                number: 2,
                title: "Baro knob check (QNH / indicated alt)",
                cockpitInstruction: "With 0x2201 and 0x2203 subscribed from Step 1, tap Start, turn the panel altimeter baro knob +0.30 inHg, hold 5 s, turn back to field QNH, hold 5 s, then tap Finish step.",
                isAutomated: false,
                isOptional: false
            ),
            GuidedStep(
                id: "committed-hold",
                number: 3,
                title: "Committed Hold on navigator",
                cockpitInstruction: "Tap Start, create a Hold at any waypoint on the navigator, press Load Hold (commit it, not just preview), wait 6 s for auto-poll, then exit or delete the Hold and tap Finish step.",
                isAutomated: false,
                isOptional: false
            ),
            GuidedStep(
                id: "obs-dto-clear",
                number: 4,
                title: "OBS/CRS, Direct-To & Clear route",
                cockpitInstruction: "Tap Start, toggle OBS/CRS or heading bug if wired, activate a Direct-To (check banner says Panel Direct-To), then clear the flight plan on the navigator (confirm EFB clears), and tap Finish step.",
                isAutomated: false,
                isOptional: false
            ),
            GuidedStep(
                id: "map-svs-check",
                number: 5,
                title: "Map & 3D view freeze check",
                cockpitInstruction: "Tap Start, leave this screen to switch Map ↔ 3D view twice, pan the map, verify live attitude moves smoothly without freezing, return here, and tap Finish step.",
                isAutomated: false,
                isOptional: false
            ),
            GuidedStep(
                id: "ahrs-axes",
                number: 6,
                title: "AHRS axes 4–6 bump",
                cockpitInstruction: "Tap Start, hold still 3 s, gently rock a wingtip or push the tail (or a slight taxi turn) if safe, hold still 3 s, then tap Finish step to isolate AHRS bytes 10–15.",
                isAutomated: false,
                isOptional: true
            ),
        ]
    }
}
