import Foundation
import Observation

/// Staging/dev-gated Connext wire record logger for diagnosing panel flight-plan and altitude data.
///
/// Completely disabled (zero allocations, zero disk I/O) when ``isEnabled`` is `false`
/// (all production builds). Auth secrets (`GRM_SALT`, challenge/response, nonces, accept tokens)
/// are unconditionally redacted.
@MainActor
@Observable
public final class ConnextDevWireLogger {
    private static let maxRecordLen = 4_096
    private static let maxReassembledLen = 16_384
    private static let maxEntries = 250
    /// Wire channel identifier `(id = (svc << 8) | src, sub)`.
    public struct ChannelTuple: Hashable, Sendable, Comparable {
        /// Combined `(svc << 8) | src` wire identifier.
        public let id: UInt16
        /// 16-bit Connext subtype.
        public let sub: UInt16

        /// Creates a channel tuple from combined `(id, sub)`.
        public init(id: UInt16, sub: UInt16 = 0) {
            self.id = id
            self.sub = sub
        }

        /// Creates a channel tuple from `(src, svc, sub)`.
        public init(src: UInt8, svc: UInt8, sub: UInt16 = 0) {
            self.id = (UInt16(svc) << 8) | UInt16(src)
            self.sub = sub
        }

        /// Source byte (`id & 0xFF`).
        public var src: UInt8 { UInt8(id & 0xFF) }
        /// Service byte (`(id >> 8) & 0xFF`).
        public var svc: UInt8 { UInt8((id >> 8) & 0xFF) }
        /// Canonical key formatted as `0xXXXX/0xXXXX`.
        public var key: String { String(format: "0x%04X/0x%04X", id, sub) }

        public static func < (lhs: ChannelTuple, rhs: ChannelTuple) -> Bool {
            if lhs.sub != rhs.sub { return lhs.sub < rhs.sub }
            return lhs.id < rhs.id
        }
    }

    /// Live RX statistics and short preview for one observed wire channel.
    public struct ObservedChannel: Identifiable, Equatable, Sendable {
        /// Channel tuple.
        public let tuple: ChannelTuple
        /// Stable identifier (`tuple.key`).
        public var id: String { tuple.key }
        /// Total framed RX records received on this tuple in the current session.
        public var rxCount: UInt64
        /// Length of the most recent payload in bytes.
        public var lastLen: Int
        /// Short printable ASCII or hex preview of the most recent payload.
        public var lastPreview: String
        /// Timestamp of the last payload change.
        public var lastPayloadChangedAt: Date
        /// Number of distinct payload updates observed.
        public var payloadChanges: UInt64
        /// `true` for the baseline channels already subscribed/used by the app.
        public let isBaselineSubscribed: Bool
    }

    /// Snapshot of observed channel counters used to diff probe windows or guided steps.
    public struct ProbeWindowSnapshot: Sendable {
        fileprivate let counts: [ChannelTuple: (rxCount: UInt64, payloadChanges: UInt64)]
    }

    /// The standard Flight Stream 210 channels already subscribed or handled by the app.
    nonisolated public static let baselineChannels: Set<ChannelTuple> = [
        ChannelTuple(id: 0x0000, sub: 0x0000),
        ChannelTuple(id: 0x0002, sub: 0x0000),
        ChannelTuple(id: 0x0004, sub: 0x0000),
        ChannelTuple(id: 0x1000, sub: 0x0000),
        ChannelTuple(id: 0x1003, sub: 0x0000),
        ChannelTuple(id: 0x1009, sub: 0x0000),
        ChannelTuple(id: 0x2000, sub: 0x0000),
        ChannelTuple(id: 0x2001), ChannelTuple(id: 0x2003), ChannelTuple(id: 0x2005),
        ChannelTuple(id: 0x2002, sub: 0x0000),
        ChannelTuple(id: 0x2004, sub: 0x0000),
        ChannelTuple(id: 0x2010, sub: 0x0000),
        ChannelTuple(id: 0x2100, sub: 0x0000),
        ChannelTuple(id: 0x2110, sub: 0x0000),
        ChannelTuple(id: 0x2200, sub: 0x0000),
        ChannelTuple(id: 0x2202, sub: 0x0000),
        ChannelTuple(id: 0x3002, sub: 0x0000),
        ChannelTuple(id: 0x3010, sub: 0x0000),
        ChannelTuple(id: 0x5000, sub: 0x1000),
        ChannelTuple(id: 0x5002, sub: 0x1000),
        ChannelTuple(id: 0x5010, sub: 0x1000),
        ChannelTuple(id: 0x5020, sub: 0x1000),
    ]

    /// `UserDefaults` key controlling whether raw Connext TSV flight capture is enabled in staging/dev builds.
    public static let rawCaptureEnabledDefaultsKey = "com.sokolysystems.flightdeck.connextDevRawCapture.v1"

    private struct StreamKey: Hashable {
        let dir: String
        let src: UInt8
        let svc: UInt8
        let sub: UInt16
    }

    private struct StreamDecoder {
        let dir: String
        var buffer: [UInt8] = []
        var fragments: [StreamKey: [UInt8]] = [:]
    }

    /// Whether the staging gate and the logging preference both permit recording.
    public let isEnabled: Bool
    /// Optional path to the rolling log file (`<Documents>/connext-dev.log` when active).
    public let logFileURL: URL?
    /// Root containing one directory per recorded flight.
    public let rawCaptureDirectoryURL: URL?
    /// Staging-only switch. Turning it off also pauses periodic clock rows.
    public var isRawCaptureEnabled: Bool {
        didSet {
            guard isEnabled else {
                if isRawCaptureEnabled { isRawCaptureEnabled = false }
                return
            }
            if persistRawCaptureSetting {
                UserDefaults.standard.set(isRawCaptureEnabled, forKey: Self.rawCaptureEnabledDefaultsKey)
            }
            if !isRawCaptureEnabled {
                recording?.disconnect(at: RecordingInstant(), pause: true)
                recordingStarted = false
            } else if connected {
                panelConnected()
            }
        }
    }
    /// Storage and recording status sampled on the writer queue.
    public private(set) var hasRecordingSpace: Bool?
    public private(set) var writingRecording = false
    public var recordingReady: Bool {
        isEnabled && isRawCaptureEnabled && writingRecording && hasRecordingSpace == true && rawCaptureFileURL != nil
    }
    /// Shown only in Receivers, once per stopped recording.
    public private(set) var recordingWarning: String?
    /// Folders ready for explicit sharing.
    public private(set) var savedFlights: [URL] = []
    /// Reports are also available offline with no known flight phase.
    public internal(set) var reportOnGround = true
    @ObservationIgnored var lastReportPhase = "unknown"
    /// The current report request is still running.
    public internal(set) var reportBusy = false
    /// Scope of the most recent report request.
    public internal(set) var reportIncludesSaved = false
    /// Latest completed ground evaluation.
    public internal(set) var flightReport: ConnextFlightReport?
    public internal(set) var reportUpdated: Date?
    public internal(set) var reportFailed = false
    public internal(set) var stepPending = false
    public internal(set) var evaluatedFolder: URL?
    @ObservationIgnored var reportGeneration: UInt64?
    @ObservationIgnored var reportTask: Task<Void, Never>?
    @ObservationIgnored private var recording: ConnextRecordingQueue?
    @ObservationIgnored private(set) var connected = false {
        didSet { reportPhase(lastReportPhase) }
    }
    @ObservationIgnored var recordingStarted = false
    @ObservationIgnored var state = ConnextRecordingState()
    @ObservationIgnored var previousState: ConnextRecordingState?
    @ObservationIgnored var lastEvent: UInt64 = 0
    @ObservationIgnored let observers = RecordingObservers()
    /// Active raw TSV capture file URL, created lazily on the first captured record.
    public private(set) var rawCaptureFileURL: URL?
    /// Number of framed records written (or buffered) in the current raw capture file.
    public private(set) var rawCaptureRecords: UInt64 = 0
    /// Total bytes written to disk for the current raw capture file.
    public private(set) var rawCaptureBytes: Int = 0
    /// Most recent formatted wire log entries (newest last, capped at 250 entries).
    public private(set) var recentEntries: [String] = []
    /// Monotonic revision incremented on each appended or cleared entry batch.
    public private(set) var revision: UInt64 = 0
    /// Capabilities advertised by the connected panel (`RX svc=0x00 src=0x00 sub=0x0000`).
    public private(set) var advertisedCaps: [ChannelTuple] = []
    /// Published snapshot of observed RX channels (non-baseline discoveries sorted first).
    public private(set) var observedChannels: [ObservedChannel] = []

    @ObservationIgnored private let persistRawCaptureSetting: Bool
    @ObservationIgnored private var rxDecoder = StreamDecoder(dir: "RX")
    @ObservationIgnored private var txDecoder = StreamDecoder(dir: "TX")
    @ObservationIgnored private var lastBodyByKey: [StreamKey: [UInt8]] = [:]
    @ObservationIgnored private var channelStatsByTuple: [ChannelTuple: ObservedChannel] = [:]
    @ObservationIgnored private var lastObservedBodyByTuple: [ChannelTuple: [UInt8]] = [:]
    @ObservationIgnored private var seenNmeaPrefixes: Set<String> = []
    @ObservationIgnored private var seenSimpleStreams: Set<StreamKey> = []
    @ObservationIgnored private var seenControlBodies: Set<[UInt8]> = []
    @ObservationIgnored private var lastFisbSummary: String?
    @ObservationIgnored private var lastBaroLoggedFt: Float?
    @ObservationIgnored private var lastBaroLoggedDate: Date = .distantPast
    @ObservationIgnored private var capsLogged: Bool = false
    private static let isoFormatter: ISO8601DateFormatter = {
        let fmt = ISO8601DateFormatter()
        fmt.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return fmt
    }()

    /// Creates a logger gated by `FlightDeckBuildGate.resolveEnvironment() == .staging` by default.
    public convenience init(
        isEnabled: Bool? = nil,
        logFileURL: URL? = nil,
        rawCaptureDirectoryURL: URL? = nil,
        rawCaptureEnabled: Bool? = nil
    ) {
        self.init(access: .live, isEnabled: isEnabled, logFileURL: logFileURL,
                  rawCaptureDirectoryURL: rawCaptureDirectoryURL, rawCaptureEnabled: rawCaptureEnabled)
    }

    init(
        access: ConnextRecordingAccess?, isEnabled: Bool? = nil,
        logFileURL: URL? = nil, rawCaptureDirectoryURL: URL? = nil, rawCaptureEnabled: Bool? = nil
    ) {
        let active = access != nil && (isEnabled ?? true)
        self.isEnabled = active
        self.persistRawCaptureSetting = (rawCaptureEnabled == nil)
        if active {
            let resolvedLogURL: URL?
            if let logFileURL {
                resolvedLogURL = logFileURL
            } else {
                let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
                resolvedLogURL = docs?.appendingPathComponent("connext-dev.log")
            }
            self.logFileURL = resolvedLogURL
            self.rawCaptureDirectoryURL = rawCaptureDirectoryURL ?? resolvedLogURL?.deletingLastPathComponent().appendingPathComponent("connext-flights", isDirectory: true)
            let stored = UserDefaults.standard.object(forKey: Self.rawCaptureEnabledDefaultsKey) as? Bool ?? true
            self.isRawCaptureEnabled = rawCaptureEnabled ?? stored
        } else {
            self.logFileURL = nil
            self.rawCaptureDirectoryURL = nil
            self.isRawCaptureEnabled = false
        }
        if let directory = self.rawCaptureDirectoryURL {
            recording = ConnextRecordingQueue(access: access, root: directory) { [weak self] in self?.publish($0) }
            observeLifecycle()
        }
    }

    /// Absolute filesystem path to the active rolling log file, or `nil` when disabled.
    public var logFilePath: String? { logFileURL?.path }

    /// Feeds raw inbound Connext bytes from the panel.
    public func recordInbound(_ data: Data) {
        guard isEnabled, !data.isEmpty else { return }
        if !recordingStarted && isRawCaptureEnabled { panelConnected() }
        ingest(Array(data), into: &rxDecoder)
    }

    /// Feeds outbound Connext packets written toward the panel.
    public func recordOutbound(_ packets: [[UInt8]]) {
        guard isEnabled, !packets.isEmpty else { return }
        if !recordingStarted && isRawCaptureEnabled { panelConnected() }
        for packet in packets where !packet.isEmpty {
            ingest(packet, into: &txDecoder)
        }
    }

    /// Marks a Connext session reset/reconnect and clears per-session dedup caches.
    public func recordSessionReset() {
        guard isEnabled else { return }
        flushRawCapture()
        rxDecoder.buffer.removeAll()
        rxDecoder.fragments.removeAll()
        txDecoder.buffer.removeAll()
        txDecoder.fragments.removeAll()
        lastBodyByKey.removeAll()
        channelStatsByTuple.removeAll()
        lastObservedBodyByTuple.removeAll()
        observedChannels.removeAll()
        advertisedCaps.removeAll()
        seenNmeaPrefixes.removeAll()
        seenSimpleStreams.removeAll()
        seenControlBodies.removeAll()
        lastFisbSummary = nil
        lastBaroLoggedFt = nil
        lastBaroLoggedDate = .distantPast
        capsLogged = false
        appendLine("SYS session reset")
    }

    /// Writes a timestamped marker comment into both the rolling log and the active raw TSV capture.
    ///
    /// Marker rows start with `# MARKER` so TSV parsers treat them as comments.
    /// Strictly no-op when ``isEnabled`` is `false`.
    public func recordMarker(_ label: String, detail: String = "") {
        guard isEnabled else { return }
        recordMarker(label, detail: detail, at: RecordingInstant())
    }

    func recordMarker(_ label: String, detail: String, at now: RecordingInstant) {
        let cleanLabel = Self.sanitizeMarkerField(label)
        let cleanDetail = Self.sanitizeMarkerField(detail)
        let logText = cleanDetail.isEmpty ? "MARK \(cleanLabel)" : "MARK \(cleanLabel) — \(cleanDetail)"
        appendLine(logText)
        guard isRawCaptureEnabled, recordingStarted else { return }
        enqueue(rowAt: now) { writer in
            writer.record("# MARKER", "\(cleanLabel)\t\(cleanDetail)", at: now)
            writer.flush()
        }
    }

    /// Captures current observed RX counters for diffing a probe window or guided cockpit step.
    public func captureProbeWindowSnapshot() -> ProbeWindowSnapshot {
        guard isEnabled else { return ProbeWindowSnapshot(counts: [:]) }
        var map: [ChannelTuple: (rxCount: UInt64, payloadChanges: UInt64)] = [:]
        map.reserveCapacity(channelStatsByTuple.count)
        for (tuple, info) in channelStatsByTuple {
            map[tuple] = (info.rxCount, info.payloadChanges)
        }
        return ProbeWindowSnapshot(counts: map)
    }

    /// Returns channels that first appeared or changed payload since `snapshot`.
    public func diffSince(
        _ snapshot: ProbeWindowSnapshot,
        includeBaseline: Bool = false
    ) -> (newChannels: [ObservedChannel], changedChannels: [ObservedChannel]) {
        guard isEnabled else { return ([], []) }
        var newlySeen: [ObservedChannel] = []
        var changed: [ObservedChannel] = []
        for (tuple, info) in channelStatsByTuple {
            if !includeBaseline && info.isBaselineSubscribed {
                continue
            }
            if let prev = snapshot.counts[tuple] {
                if info.payloadChanges > prev.payloadChanges {
                    changed.append(info)
                }
            } else {
                newlySeen.append(info)
            }
        }
        newlySeen.sort { $0.tuple < $1.tuple }
        changed.sort { $0.tuple < $1.tuple }
        return (newlySeen, changed)
    }

    /// Publishes the latest in-memory RX channel statistics into ``observedChannels``.
    public func refreshObservedChannels() {
        guard isEnabled else { return }
        let sorted = channelStatsByTuple.values.sorted { lhs, rhs in
            if lhs.isBaselineSubscribed != rhs.isBaselineSubscribed {
                return !lhs.isBaselineSubscribed
            }
            return lhs.tuple < rhs.tuple
        }
        observedChannels = sorted
    }

    /// Open a new flight or resume one within the disconnect grace period.
    public func panelConnected() {
        guard isEnabled else { return }
        connected = true
        guard isRawCaptureEnabled else { return }
        recording?.connect(at: RecordingInstant())
        recordingStarted = true
        previousState = nil
        recordState()
    }

    /// Flush immediately and start the 30 minute grace period.
    public func panelDisconnected() {
        guard isEnabled else { return }
        connected = false
        recording?.disconnect(at: RecordingInstant(), pause: !isRawCaptureEnabled)
    }

    func enqueue(rowAt now: RecordingInstant? = nil, _ work: @escaping @Sendable (ConnextFlightWriter) -> Void) {
        guard let recording, !recording.submit(work), let now else { return }
        let current = state
        recording.drop(at: now) { current.json() }
    }

    private func publish(_ snapshot: ConnextRecordingQueue.Snapshot) {
        if hasRecordingSpace != snapshot.hasSpace { hasRecordingSpace = snapshot.hasSpace }
        if writingRecording != snapshot.writing { writingRecording = snapshot.writing }
        if snapshot.file != rawCaptureFileURL { rawCaptureFileURL = snapshot.file }
        if savedFlights != snapshot.folders { savedFlights = snapshot.folders }
        if rawCaptureRecords != snapshot.records { rawCaptureRecords = snapshot.records }
        if rawCaptureBytes != snapshot.bytes { rawCaptureBytes = snapshot.bytes }
        if isRawCaptureEnabled, recordingWarning != snapshot.warning { recordingWarning = snapshot.warning }
    }

    /// Schedule a flush without waiting on the file system.
    public func flushRawCapture() { recording?.flush() }

    /// Wait asynchronously for already submitted records and metadata.
    func drainRecording() async {
        if let snapshot = await recording?.drain() { publish(snapshot) }
    }

    /// Newest flight folders first.
    public func listRawCaptureURLs() -> [URL] { savedFlights }

    /// Clears both the in-memory ring buffer and the on-disk log file.
    public func clear() {
        guard isEnabled else { return }
        recentEntries.removeAll()
        lastBodyByKey.removeAll()
        channelStatsByTuple.removeAll()
        lastObservedBodyByTuple.removeAll()
        observedChannels.removeAll()
        advertisedCaps.removeAll()
        seenNmeaPrefixes.removeAll()
        seenSimpleStreams.removeAll()
        seenControlBodies.removeAll()
        lastFisbSummary = nil
        lastBaroLoggedFt = nil
        lastBaroLoggedDate = .distantPast
        capsLogged = false
        if let url = logFileURL {
            enqueue { _ in try? FileManager.default.removeItem(at: url) }
        }
        revision &+= 1
    }

    /// The in-memory ring. Share the rolling file for older entries.
    public func exportText() -> String { recentEntries.joined(separator: "\n") }

    private func ingest(_ bytes: [UInt8], into decoder: inout StreamDecoder) {
        decoder.buffer.append(contentsOf: bytes)
        while decoder.buffer.count >= 4 {
            if decoder.buffer[0] != 0x01 {
                decoder.buffer.removeFirst()
                continue
            }
            let totalLen = Int(decoder.buffer[1]) | (Int(decoder.buffer[2]) << 8)
            let kind = decoder.buffer[3]
            let reqHeader: Int
            switch kind {
            case 0x02: reqHeader = 4
            case 0x00, 0x04, 0x08, 0x0C: reqHeader = 8
            default:
                decoder.buffer.removeFirst()
                continue
            }
            if totalLen < reqHeader || totalLen > Self.maxRecordLen {
                decoder.buffer.removeFirst()
                continue
            }
            if decoder.buffer.count < totalLen {
                return
            }
            let frame = Array(decoder.buffer.prefix(totalLen))
            decoder.buffer.removeFirst(totalLen)
            processFrame(frame, kind: kind, decoder: &decoder)
        }
    }

    private func processFrame(_ frame: [UInt8], kind: UInt8, decoder: inout StreamDecoder) {
        let dir = decoder.dir
        if kind != 0x02, frame[4] == 8, frame[5] == 16 {
            // Never pass paired-device bytes to reassembly, previews or a disk queue.
            let length = frame.count - 8
            let safe: [UInt8] = [1, 10, 0, kind, 8, 16, frame[6], frame[7], UInt8(length & 255), UInt8(length >> 8)]
            recordRawFrame(safe, kind: kind, direction: dir == "RX" ? "device_to_controller" : "controller_to_device")
            appendLine("\(dir) 0x1008 len=\(length)")
            return
        }
        recordRawFrame(
            frame,
            kind: kind,
            direction: dir == "RX" ? "device_to_controller" : "controller_to_device"
        )
        if kind == 0x02 {
            let body = Array(frame.dropFirst(4))
            logControlRecord(dir: dir, body: body)
            return
        }
        let src = frame[4]
        let svc = frame[5]
        let sub = UInt16(frame[6]) | (UInt16(frame[7]) << 8)
        let rawBody = Array(frame.dropFirst(8))
        let key = StreamKey(dir: dir, src: src, svc: svc, sub: sub)

        let body: [UInt8]
        switch kind {
        case 0x0C:
            decoder.fragments.removeValue(forKey: key)
            body = rawBody
        case 0x04:
            guard decoder.fragments.count < 8 || decoder.fragments[key] != nil else { return }
            decoder.fragments[key] = rawBody.count <= Self.maxReassembledLen ? rawBody : nil
            return
        case 0x00:
            guard var acc = decoder.fragments[key], acc.count + rawBody.count <= Self.maxReassembledLen else {
                decoder.fragments.removeValue(forKey: key)
                return
            }
            acc.append(contentsOf: rawBody)
            decoder.fragments[key] = acc
            return
        case 0x08:
            guard var acc = decoder.fragments.removeValue(forKey: key),
                  acc.count + rawBody.count <= Self.maxReassembledLen else {
                return
            }
            acc.append(contentsOf: rawBody)
            body = acc
        default:
            return
        }
        logDataRecord(key: key, kind: kind, body: body)
    }

    private func logControlRecord(dir: String, body: [UInt8]) {
        if seenControlBodies.count >= 128 { seenControlBodies.removeAll(keepingCapacity: true) }
        if dir == "TX", body.count == 9, body.starts(with: [0x00, 0x00, 0x00, 0x00, 0x01]) {
            let keyBytes = [UInt8](body)
            if !seenControlBodies.insert(keyBytes).inserted { return }
            appendLine("\(dir) CTRL poll len=\(body.count) hex=\(hex(body))")
            return
        }
        if seenControlBodies.insert([UInt8(dir.utf8.first ?? 0)] + body).inserted {
            appendLine("\(dir) CTRL len=\(body.count) hex=\(hex(body, limit: 128))")
        }
    }

    private func logDataRecord(key: StreamKey, kind: UInt8, body: [UInt8]) {
        if lastBodyByKey.count >= 256 { lastBodyByKey.removeAll() }
        if seenSimpleStreams.count >= 256 { seenSimpleStreams.removeAll() }
        if seenNmeaPrefixes.count >= 128 { seenNmeaPrefixes.removeAll() }
        let header = String(format: "%@ K=0x%02X svc=0x%02X src=0x%02X sub=0x%04X len=%d", key.dir, kind, key.svc, key.src, key.sub, body.count)

        if key.dir == "RX",
           !(key.svc == 0x00 && (key.src == 0x01 || key.src == 0x02 || key.src == 0x03 || key.src == 0x04)) {
            trackObservedRx(src: key.src, svc: key.svc, sub: key.sub, body: body)
        }

        switch key.svc {
        case 0x00:
            if key.src == 0x01 || key.src == 0x02 || key.src == 0x03 || key.src == 0x04 {
                appendLine("\(header) <auth redacted>")
                return
            }
            if key.dir == "RX", key.src == 0x00, key.sub == 0x0000, (32...1024).contains(body.count), body.count.isMultiple(of: 4), !capsLogged {
                capsLogged = true
                var pairs: [String] = []
                var tuples: [ChannelTuple] = []
                var idx = 0
                while idx + 3 < body.count {
                    let capId = UInt16(body[idx]) | (UInt16(body[idx + 1]) << 8)
                    let capSub = UInt16(body[idx + 2]) | (UInt16(body[idx + 3]) << 8)
                    pairs.append(String(format: "0x%04X/0x%04X", capId, capSub))
                    tuples.append(ChannelTuple(id: capId, sub: capSub))
                    idx += 4
                }
                advertisedCaps = tuples
                appendLine("\(header) CAPS count=\(pairs.count) [\(pairs.joined(separator: ", "))]")
                return
            }
            if lastBodyByKey[key] != body {
                lastBodyByKey[key] = body
                appendLine("\(header) hex=\(hex(body, limit: 128))")
            }

        case 0x50:
            if key.dir == "RX", lastBodyByKey[key] == body { return }
            lastBodyByKey[key] = body
            if isMostlyPrintable(body) {
                let text = String(decoding: body, as: UTF8.self).trimmingCharacters(in: CharacterSet(charactersIn: "\0\r\n"))
                appendLine("\(header) ascii=\"\(text)\"")
            } else {
                appendLine("\(header) hex=\(hex(body, limit: 256)) ascii=\"\(safeAscii(body, limit: 128))\"")
            }

        case 0x10:
            if lastBodyByKey[key] == body { return }
            lastBodyByKey[key] = body
            appendLine("\(header) ascii=\"\(safeAscii(body, limit: 160))\" hex=\(hex(body, limit: 128))")

        case 0x22:
            if key.src == 0x00, key.sub == 0x0000, body.count == 4 {
                let bits = UInt32(body[0]) | (UInt32(body[1]) << 8) | (UInt32(body[2]) << 16) | (UInt32(body[3]) << 24)
                let ft = Float(bitPattern: bits)
                let now = Date()
                if let prev = lastBaroLoggedFt,
                   abs(ft - prev) < 25.0,
                   now.timeIntervalSince(lastBaroLoggedDate) < 30.0 {
                    return
                }
                lastBaroLoggedFt = ft
                lastBaroLoggedDate = now
                appendLine(String(format: "%@ BARO ft=%.1f hex=%@", header, ft, hex(body)))
            } else if lastBodyByKey[key] != body {
                lastBodyByKey[key] = body
                appendLine("\(header) ALT-OTHER hex=\(hex(body, limit: 256)) ascii=\"\(safeAscii(body, limit: 128))\"")
            }

        case 0x20:
            let text = String(decoding: body, as: UTF8.self).trimmingCharacters(in: CharacterSet(charactersIn: "\0\r\n "))
            let prefix = text.split(separator: ",", maxSplits: 1).first.map(String.init) ?? ""
            let isStandard = ["$GPGGA", "$GPRMC", "$GPGSA", "$PGRMV", "$GNGGA", "$GNRMC"].contains(prefix)
            if isStandard {
                if seenNmeaPrefixes.insert("\(key.dir):\(prefix)").inserted {
                    appendLine("\(header) nmea=\"\(text)\"")
                }
            } else if lastBodyByKey[key] != body {
                lastBodyByKey[key] = body
                appendLine("\(header) NMEA-OTHER ascii=\"\(safeAscii(body, limit: 160))\" hex=\(hex(body, limit: 128))")
            }

        case 0x21:
            if key.src == 0x00 || key.src == 0x10 {
                if seenSimpleStreams.insert(key).inserted {
                    if key.src == 0x00, body.count == 16 {
                        let fmt = UInt32(body[0]) | (UInt32(body[1]) << 8) | (UInt32(body[2]) << 16) | (UInt32(body[3]) << 24)
                        let scale = 180.0 / 32_768.0
                        let hdg = Double(Int16(bitPattern: UInt16(body[4]) | (UInt16(body[5]) << 8))) * scale
                        let pitch = Double(Int16(bitPattern: UInt16(body[6]) | (UInt16(body[7]) << 8))) * scale
                        let roll = Double(Int16(bitPattern: UInt16(body[8]) | (UInt16(body[9]) << 8))) * scale
                        appendLine(String(format: "%@ AHRS fmt=0x%08X hdg=%.1f pitch=%.1f roll=%.1f hex=%@", header, fmt, hdg, pitch, roll, hex(body, limit: 32)))
                    } else {
                        appendLine("\(header) AHRS sample hex=\(hex(body, limit: 48))")
                    }
                }
            } else if lastBodyByKey[key] != body {
                lastBodyByKey[key] = body
                appendLine("\(header) AHRS-OTHER hex=\(hex(body, limit: 256)) ascii=\"\(safeAscii(body, limit: 128))\"")
            }

        case 0x30:
            if key.src == 0x10 {
                let count = body.first.map(Int.init) ?? 0
                let apduSummary = summarizeFisbApdus(in: body, count: count)
                let stateTag = apduSummary.hasPayload ? "data" : "empty"
                let pidsPart: String
                let dedupSuffix: String
                if !apduSummary.productIds.isEmpty {
                    let joined = apduSummary.productIds.map(String.init).joined(separator: ",")
                    pidsPart = " pids=[\(joined)]"
                    dedupSuffix = "\(stateTag):\(joined)"
                } else if let sampleHex = apduSummary.sampleHex {
                    pidsPart = " payload64=\(sampleHex)"
                    dedupSuffix = "\(stateTag):raw"
                } else {
                    pidsPart = ""
                    dedupSuffix = stateTag
                }
                let summary: String
                let dedupKey: String
                if body.count >= 7 {
                    var uLat = (Int32(body[1]) << 15) | (Int32(body[2]) << 7) | (Int32(body[3]) >> 1)
                    if (uLat & (1 << 22)) != 0 { uLat -= (1 << 23) }
                    var uLon = ((Int32(body[3]) & 1) << 23) | (Int32(body[4]) << 15) | (Int32(body[5]) << 7) | (Int32(body[6]) >> 1)
                    if (uLon & (1 << 23)) != 0 { uLon -= (1 << 24) }
                    let latDeg = Double(uLat) * 360.0 / Double(1 << 24)
                    let lonDeg = Double(uLon) * 360.0 / Double(1 << 24)
                    let station = String(format: "%.4f,%.4f", latDeg, lonDeg)
                    summary = "FIS-B frames=\(count) \(stateTag) station=\(station)\(pidsPart)"
                    dedupKey = "\(station):\(dedupSuffix)"
                } else {
                    summary = "FIS-B frames=\(count) \(stateTag)\(pidsPart)"
                    dedupKey = dedupSuffix
                }
                if lastFisbSummary != dedupKey {
                    lastFisbSummary = dedupKey
                    appendLine("\(header) \(summary) hex=\(hex(body, limit: 32))")
                }
            } else if key.src == 0x02 {
                if seenSimpleStreams.insert(key).inserted {
                    let slots = max((body.count - 1) / 31, 0)
                    appendLine("\(header) TRAFFIC slots=\(slots) hex=\(hex(body, limit: 48))")
                }
            } else if lastBodyByKey[key] != body {
                lastBodyByKey[key] = body
                appendLine("\(header) SURV-OTHER hex=\(hex(body, limit: 256)) ascii=\"\(safeAscii(body, limit: 128))\"")
            }

        default:
            if lastBodyByKey[key] != body {
                lastBodyByKey[key] = body
                appendLine("\(header) UNKNOWN-SVC hex=\(hex(body, limit: 512)) ascii=\"\(safeAscii(body, limit: 160))\"")
            }
        }
    }

    private func appendLine(_ payload: String) {
        let line = "\(Self.isoFormatter.string(from: Date())) \(payload)"
        recentEntries.append(line)
        if recentEntries.count > Self.maxEntries {
            recentEntries.removeFirst(recentEntries.count - Self.maxEntries)
        }
        revision &+= 1
        if let url = logFileURL { enqueue { _ in Self.appendToDisk(line, url: url) } }
    }

    nonisolated private static func appendToDisk(_ line: String, url: URL) {
        guard let data = (line + "\n").data(using: .utf8) else { return }
        let fm = FileManager.default
        if let attrs = try? fm.attributesOfItem(atPath: url.path),
           let size = attrs[.size] as? Int,
           size > 1_048_576,
           let existing = try? Data(contentsOf: url) {
            let trimmed = existing.suffix(262_144)
            try? Data(trimmed).write(to: url, options: .atomic)
        }
        defer {
            var file = url
            var flags = URLResourceValues()
            flags.isExcludedFromBackup = true
            try? file.setResourceValues(flags)
        }
        if fm.fileExists(atPath: url.path),
           let handle = try? FileHandle(forWritingTo: url) {
            defer { try? handle.close() }
            _ = try? handle.seekToEnd()
            try? handle.write(contentsOf: data)
        } else {
            try? fm.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try? data.write(to: url, options: .atomic)
        }
    }

    private func recordRawFrame(_ frame: [UInt8], kind: UInt8, direction: String) {
        guard isRawCaptureEnabled, recordingStarted else { return }
        let now = RecordingInstant()
        let safe = redactedRawFrame(frame, kind: kind)
        enqueue(rowAt: now) { writer in
            writer.record(direction, Self.encodeHex(safe.prefix(safe.count)), at: now)
        }
    }

    /// Zeroes payload bytes (`8...`) on auth records (`svc=0x00, src ∈ {0x01,0x02,0x03,0x04}`)
    /// while preserving record framing length and header bytes.
    private func redactedRawFrame(_ frame: [UInt8], kind: UInt8) -> [UInt8] {
        guard kind != 0x02,
              frame.count >= 8,
              frame[5] == 0x00,
              frame[4] == 0x01 || frame[4] == 0x02 || frame[4] == 0x03 || frame[4] == 0x04 else {
            return frame
        }
        var out = frame
        for idx in 8..<out.count {
            out[idx] = 0x00
        }
        return out
    }

    /// Scans DO-282B information frames inside `svc=0x30, src=0x10` 432-byte uplinks for 11-bit Product IDs.
    private func summarizeFisbApdus(
        in body: [UInt8],
        count: Int
    ) -> (hasPayload: Bool, productIds: [UInt16], sampleHex: String?) {
        var hasPayload = false
        var productIds: [UInt16] = []
        var firstPayloadBytes: [UInt8]?
        let uplinkCount = max(count, 0)
        for index in 0..<uplinkCount {
            let base = 1 + index * 432
            guard base + 432 <= body.count else { break }
            let appStart = base + 8
            let appEnd = base + 432
            let appBytes = Array(body[appStart..<appEnd])
            if appBytes.contains(where: { $0 != 0 }) {
                hasPayload = true
                if firstPayloadBytes == nil {
                    firstPayloadBytes = appBytes
                }
            }
            var offset = 0
            while offset + 2 <= appBytes.count {
                let b0 = appBytes[offset]
                let b1 = appBytes[offset + 1]
                let length = (Int(b0) << 1) | (Int(b1) >> 7)
                let frameType = b1 & 0x0F
                if length == 0 && frameType == 0 {
                    break
                }
                let start = offset + 2
                let end = start + length
                guard end <= appBytes.count else { break }
                if frameType == 0 && length >= 2 {
                    let pid = (UInt16(appBytes[start] & 0x1F) << 6) | (UInt16(appBytes[start + 1]) >> 2)
                    if !productIds.contains(pid) {
                        productIds.append(pid)
                    }
                }
                offset = end
            }
        }
        let sampleHex: String? = (hasPayload && productIds.isEmpty)
            ? firstPayloadBytes.map { hex($0, limit: 64) }
            : nil
        return (hasPayload, productIds, sampleHex)
    }

    private func trackObservedRx(src: UInt8, svc: UInt8, sub: UInt16, body: [UInt8]) {
        let tuple = ChannelTuple(src: src, svc: svc, sub: sub)
        let now = Date()
        let isNew = (channelStatsByTuple[tuple] == nil)
        guard !isNew || channelStatsByTuple.count < 256 else { return }
        let isBaseline = Self.baselineChannels.contains(tuple)
        let bodyChanged = (lastObservedBodyByTuple[tuple] != body)
        if bodyChanged {
            lastObservedBodyByTuple[tuple] = body
        }
        if var existing = channelStatsByTuple[tuple] {
            existing.rxCount &+= 1
            existing.lastLen = body.count
            if bodyChanged {
                existing.payloadChanges &+= 1
                existing.lastPayloadChangedAt = now
                existing.lastPreview = makePreview(body)
            }
            channelStatsByTuple[tuple] = existing
        } else {
            channelStatsByTuple[tuple] = ObservedChannel(
                tuple: tuple,
                rxCount: 1,
                lastLen: body.count,
                lastPreview: makePreview(body),
                lastPayloadChangedAt: now,
                payloadChanges: 1,
                isBaselineSubscribed: isBaseline
            )
        }
        // Only publish updates when a brand-new tuple appears or a non-baseline channel changes,
        // avoiding 25 Hz SwiftUI observation churn on routine baseline traffic/attitude streams.
        if isNew || (!isBaseline && bodyChanged) {
            refreshObservedChannels()
        }
    }

    private func makePreview(_ body: [UInt8]) -> String {
        if body.isEmpty { return "(empty)" }
        if isMostlyPrintable(body) {
            let text = safeAscii(body, limit: 40).trimmingCharacters(in: CharacterSet(charactersIn: ". "))
            if !text.isEmpty { return "\"\(text)\"" }
        }
        return hex(body, limit: 24)
    }

    private static func sanitizeMarkerField(_ raw: String) -> String {
        String(raw.prefix(1024))
            .replacingOccurrences(of: "\t", with: " ")
            .replacingOccurrences(of: "\r", with: " ")
            .replacingOccurrences(of: "\n", with: " ")
            .trimmingCharacters(in: .whitespacesAndNewlines)
    }

    nonisolated private static func encodeHex(_ input: ArraySlice<UInt8>) -> String {
        let alphabet = Array("0123456789abcdef".utf8)
        var bytes: [UInt8] = []
        bytes.reserveCapacity(input.count * 2)
        for b in input {
            bytes.append(alphabet[Int(b >> 4)])
            bytes.append(alphabet[Int(b & 15)])
        }
        return String(decoding: bytes, as: UTF8.self)
    }

    private func hex(_ bytes: [UInt8], limit: Int = 512) -> String {
        let slice = bytes.prefix(limit)
        let encoded = Self.encodeHex(slice)
        return bytes.count > limit ? "\(encoded)..." : encoded
    }

    private func isMostlyPrintable(_ bytes: [UInt8]) -> Bool {
        guard !bytes.isEmpty else { return false }
        let printable = bytes.filter { ($0 >= 0x20 && $0 <= 0x7E) || $0 == 0x00 || $0 == 0x0A || $0 == 0x0D }.count
        return printable * 10 >= bytes.count * 9
    }

    private func safeAscii(_ bytes: [UInt8], limit: Int) -> String {
        String(bytes.prefix(limit).map { b in
            (b >= 0x20 && b <= 0x7E) ? Character(UnicodeScalar(b)) : "."
        })
    }
}
