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
    private static let maxFileBytes = 1_048_576
    private static let trimKeepBytes = 262_144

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

    /// Whether logging is active (`true` only in verified staging/dev builds or injected tests).
    public let isEnabled: Bool
    /// Optional path to the rolling log file (`<Documents>/connext-dev.log` when active).
    public let logFileURL: URL?
    /// Most recent formatted wire log entries (newest last, capped at 250 entries).
    public private(set) var recentEntries: [String] = []
    /// Monotonic revision incremented on each appended or cleared entry batch.
    public private(set) var revision: UInt64 = 0

    @ObservationIgnored private var rxDecoder = StreamDecoder(dir: "RX")
    @ObservationIgnored private var txDecoder = StreamDecoder(dir: "TX")
    @ObservationIgnored private var lastBodyByKey: [StreamKey: [UInt8]] = [:]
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
    public init(isEnabled: Bool? = nil, logFileURL: URL? = nil) {
        let active = isEnabled ?? (FlightDeckBuildGate.resolveEnvironment() == .staging)
        self.isEnabled = active
        if active {
            if let logFileURL {
                self.logFileURL = logFileURL
            } else {
                let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
                self.logFileURL = docs?.appendingPathComponent("connext-dev.log")
            }
        } else {
            self.logFileURL = nil
        }
    }

    /// Absolute filesystem path to the active rolling log file, or `nil` when disabled.
    public var logFilePath: String? { logFileURL?.path }

    /// Feeds raw inbound Connext bytes from the panel.
    public func recordInbound(_ data: Data) {
        guard isEnabled, !data.isEmpty else { return }
        ingest(Array(data), into: &rxDecoder)
    }

    /// Feeds outbound Connext packets written toward the panel.
    public func recordOutbound(_ packets: [[UInt8]]) {
        guard isEnabled, !packets.isEmpty else { return }
        for packet in packets where !packet.isEmpty {
            ingest(packet, into: &txDecoder)
        }
    }

    /// Marks a Connext session reset/reconnect and clears per-session dedup caches.
    public func recordSessionReset() {
        guard isEnabled else { return }
        rxDecoder.buffer.removeAll()
        rxDecoder.fragments.removeAll()
        txDecoder.buffer.removeAll()
        txDecoder.fragments.removeAll()
        lastBodyByKey.removeAll()
        seenNmeaPrefixes.removeAll()
        seenSimpleStreams.removeAll()
        seenControlBodies.removeAll()
        lastFisbSummary = nil
        lastBaroLoggedFt = nil
        lastBaroLoggedDate = .distantPast
        capsLogged = false
        appendLine("SYS session reset")
    }

    /// Clears both the in-memory ring buffer and the on-disk log file.
    public func clear() {
        guard isEnabled else { return }
        recentEntries.removeAll()
        lastBodyByKey.removeAll()
        seenNmeaPrefixes.removeAll()
        seenSimpleStreams.removeAll()
        seenControlBodies.removeAll()
        lastFisbSummary = nil
        lastBaroLoggedFt = nil
        lastBaroLoggedDate = .distantPast
        capsLogged = false
        if let url = logFileURL {
            try? FileManager.default.removeItem(at: url)
        }
        revision &+= 1
    }

    /// Returns the full rolling log text (disk contents when available, else in-memory buffer).
    public func exportText() -> String {
        if let url = logFileURL,
           let content = try? String(contentsOf: url, encoding: .utf8),
           !content.isEmpty {
            return content
        }
        return recentEntries.joined(separator: "\n")
    }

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
        let header = String(format: "%@ K=0x%02X svc=0x%02X src=0x%02X sub=0x%04X len=%d", key.dir, kind, key.svc, key.src, key.sub, body.count)

        switch key.svc {
        case 0x00:
            if key.src == 0x01 || key.src == 0x02 || key.src == 0x03 || key.src == 0x04 {
                appendLine("\(header) <auth redacted>")
                return
            }
            if key.dir == "RX", key.src == 0x00, key.sub == 0x0000, body.count >= 32, body.count.isMultiple(of: 4), !capsLogged {
                capsLogged = true
                var pairs: [String] = []
                var idx = 0
                while idx + 3 < body.count {
                    let capId = UInt16(body[idx]) | (UInt16(body[idx + 1]) << 8)
                    let capSub = UInt16(body[idx + 2]) | (UInt16(body[idx + 3]) << 8)
                    pairs.append(String(format: "0x%04X/0x%04X", capId, capSub))
                    idx += 4
                }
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

        case 0x30:
            if key.src == 0x10 {
                let count = body.first.map(Int.init) ?? 0
                let hasPayload = body.dropFirst(9).prefix(424).contains { $0 != 0 }
                let stateTag = hasPayload ? "data" : "empty"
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
                    summary = "FIS-B frames=\(count) \(stateTag) station=\(station)"
                    dedupKey = "\(station):\(stateTag)"
                } else {
                    summary = "FIS-B frames=\(count) \(stateTag)"
                    dedupKey = stateTag
                }
                if lastFisbSummary != dedupKey {
                    lastFisbSummary = dedupKey
                    appendLine("\(header) \(summary) hex=\(hex(body, limit: 32))")
                }
            } else if seenSimpleStreams.insert(key).inserted {
                let slots = max((body.count - 1) / 31, 0)
                appendLine("\(header) TRAFFIC slots=\(slots) hex=\(hex(body, limit: 48))")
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
        appendToDisk(line)
    }

    private func appendToDisk(_ line: String) {
        guard let url = logFileURL, let data = (line + "\n").data(using: .utf8) else { return }
        let fm = FileManager.default
        if let attrs = try? fm.attributesOfItem(atPath: url.path),
           let size = attrs[.size] as? Int,
           size > Self.maxFileBytes,
           let existing = try? Data(contentsOf: url) {
            let trimmed = existing.suffix(Self.trimKeepBytes)
            try? Data(trimmed).write(to: url, options: .atomic)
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

    private func hex(_ bytes: [UInt8], limit: Int = 512) -> String {
        let slice = bytes.prefix(limit)
        let encoded = slice.map { String(format: "%02x", $0) }.joined()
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
