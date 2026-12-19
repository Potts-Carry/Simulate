import Foundation
import Network
import QuartzCore
import flightdeck_ffiFFI

/// Role currently active on the local device for ultra-low-latency `CockpitFeed`.
public enum CockpitFeedRole: String, Equatable, Sendable {
    case off
    case emitting
    case receiving
}

/// Decoded JSON status snapshot returned by `flightdeck_session_cockpit_feed_status_json`.
public struct CockpitFeedSummary: Decodable, Equatable, Sendable {
    public var enabled: Bool
    public var hasKey: Bool
    public var uidHash: String
    public var activeSenderId: UInt64
    public var activeSourceLabel: String
    public var activePriority: UInt8
    public var rxRateHz: Double
    public var txPackets: UInt64
    public var rxPackets: UInt64
    public var estimatedLatencyMs: Double
    public var authRejected: UInt64
    public var replayRejected: UInt64
    public var mountCagedFallback: Bool

    public static let empty = CockpitFeedSummary(
        enabled: false,
        hasKey: false,
        uidHash: "",
        activeSenderId: 0,
        activeSourceLabel: "",
        activePriority: 0,
        rxRateHz: 0.0,
        txPackets: 0,
        rxPackets: 0,
        estimatedLatencyMs: 0.0,
        authRejected: 0,
        replayRejected: 0,
        mountCagedFallback: false
    )

    enum CodingKeys: String, CodingKey {
        case enabled
        case hasKey = "has_key"
        case uidHash = "uid_hash"
        case activeSenderId = "active_sender_id"
        case activeSourceLabel = "active_source_label"
        case activePriority = "active_priority"
        case rxRateHz = "rx_rate_hz"
        case txPackets = "tx_packets"
        case rxPackets = "rx_packets"
        case estimatedLatencyMs = "estimated_latency_ms"
        case authRejected = "auth_rejected"
        case replayRejected = "replay_rejected"
        case mountCagedFallback = "mount_caged_fallback"
    }
}

/// Generates and persists a stable per-device 64-bit `CockpitFeed` sender ID.
public enum CockpitFeedDeviceId {
    private static let defaultsKey = "sokoly.efb.cockpitFeed.senderId.v1"

    public static func loadOrCreate(defaults: UserDefaults = .standard) -> UInt64 {
        if let existing = defaults.object(forKey: defaultsKey) as? NSNumber {
            let val = existing.uint64Value
            if val != 0 { return val }
        }
        var generated = UInt64.random(in: 1...UInt64.max)
        if generated == 0 { generated = 1 }
        defaults.set(NSNumber(value: generated), forKey: defaultsKey)
        return generated
    }

    public static func randomNonceEpoch() -> UInt32 {
        let epoch = UInt32.random(in: 1...UInt32.max)
        return epoch == 0 ? 1 : epoch
    }
}

/// Monotonic microsecond clock matching Rust `CockpitFeed` timing calls.
@inline(__always)
public func cockpitFeedNowMonoUs() -> UInt64 {
    DispatchTime.now().uptimeNanoseconds / 1_000
}

/// Peer-to-peer AWDL / Wi-Fi UDP listener advertising `_sokoly-feed._udp` via Bonjour.
public final class CockpitFeedUdpListener: @unchecked Sendable {
    public static let serviceType = "_sokoly-feed._udp"

    private let queue = DispatchQueue(label: "sim.flightdeck.cockpitfeed.rx", qos: .userInteractive)
    private let lock = NSLock()
    private var listener: NWListener?
    private var _boundPort: UInt16?
    private let onStateChange: @Sendable (Bool, UInt16?) -> Void
    private let onDatagram: @Sendable (Data, UInt64) -> Void

    public var boundPort: UInt16? {
        lock.withLock { _boundPort }
    }

    public init(
        onStateChange: @escaping @Sendable (Bool, UInt16?) -> Void = { _, _ in },
        onDatagram: @escaping @Sendable (Data, UInt64) -> Void
    ) {
        self.onStateChange = onStateChange
        self.onDatagram = onDatagram
    }

    public func start(port: UInt16 = 0, advertiseBonjour: Bool = true, uidHash: String = "") {
        stop()
        let params = NWParameters.udp
        params.includePeerToPeer = true
        params.allowLocalEndpointReuse = true
        params.serviceClass = .interactiveVideo

        let nwListener: NWListener
        do {
            if port > 0, let nwPort = NWEndpoint.Port(rawValue: port) {
                nwListener = try NWListener(using: params, on: nwPort)
            } else {
                nwListener = try NWListener(using: params)
            }
        } catch {
            onStateChange(false, nil)
            return
        }

        if advertiseBonjour {
            var txt = NWTXTRecord()
            txt["v"] = "1"
            txt["role"] = "rx"
            if !uidHash.isEmpty {
                txt["uid_hash"] = uidHash
            }
            nwListener.service = NWListener.Service(type: Self.serviceType, txtRecord: txt)
        }

        lock.withLock { listener = nwListener }
        nwListener.stateUpdateHandler = { [weak self, weak nwListener] state in
            guard let self, let nwListener else { return }
            let isCurrent = self.lock.withLock { self.listener === nwListener }
            guard isCurrent else { return }
            switch state {
            case .ready:
                let actualPort = nwListener.port?.rawValue
                self.lock.withLock { self._boundPort = actualPort }
                self.onStateChange(true, actualPort)
            case .failed, .cancelled:
                self.lock.withLock { self._boundPort = nil }
                self.onStateChange(false, nil)
            default:
                break
            }
        }
        nwListener.newConnectionHandler = { [weak self] conn in
            guard let self else { return }
            conn.start(queue: self.queue)
            self.receiveLoop(on: conn)
        }
        nwListener.start(queue: queue)
    }

    public func stop() {
        let prev = lock.withLock { () -> NWListener? in
            let l = listener
            listener = nil
            _boundPort = nil
            return l
        }
        prev?.stateUpdateHandler = nil
        prev?.cancel()
    }

    private func receiveLoop(on conn: NWConnection) {
        conn.receiveMessage { [weak self] data, _, _, error in
            guard let self else { return }
            if let data, !data.isEmpty {
                let rxMonoUs = cockpitFeedNowMonoUs()
                self.onDatagram(data, rxMonoUs)
            }
            if error == nil {
                self.receiveLoop(on: conn)
            }
        }
    }
}

/// Peer-to-peer AWDL / Wi-Fi UDP emitter discovering Vision Pro receivers via `_sokoly-feed._udp`.
public final class CockpitFeedUdpEmitter: @unchecked Sendable {
    private let queue = DispatchQueue(label: "sim.flightdeck.cockpitfeed.tx", qos: .userInteractive)
    private let lock = NSLock()
    private var browser: NWBrowser?
    private var connections: [String: NWConnection] = [:]
    private var uidHashFilter: String = ""
    private let onPeerCountChange: @Sendable (Int) -> Void

    public var peerCount: Int {
        lock.withLock { connections.count }
    }

    public init(onPeerCountChange: @escaping @Sendable (Int) -> Void = { _ in }) {
        self.onPeerCountChange = onPeerCountChange
    }

    public func startBrowsing(uidHash: String = "") {
        stopBrowsingOnly()
        lock.withLock { uidHashFilter = uidHash }
        let params = NWParameters.udp
        params.includePeerToPeer = true
        params.serviceClass = .interactiveVideo
        let descriptor = NWBrowser.Descriptor.bonjourWithTXTRecord(
            type: CockpitFeedUdpListener.serviceType,
            domain: nil
        )
        let nwBrowser = NWBrowser(for: descriptor, using: params)
        lock.withLock { browser = nwBrowser }
        nwBrowser.browseResultsChangedHandler = { [weak self] results, _ in
            self?.syncDiscoveredPeers(results)
        }
        nwBrowser.start(queue: queue)
    }

    public func updateUidHashFilter(_ uidHash: String) {
        lock.withLock { uidHashFilter = uidHash }
    }

    /// Adds a direct UDP endpoint (used by automated loopback tests or manual debugging).
    public func addDirectPeer(host: String, port: UInt16) {
        guard let nwPort = NWEndpoint.Port(rawValue: port) else { return }
        let endpoint = NWEndpoint.hostPort(host: NWEndpoint.Host(host), port: nwPort)
        let key = "direct:\(host):\(port)"
        let count = openConnectionIfNeeded(key: key, endpoint: endpoint)
        onPeerCountChange(count)
    }

    /// Sends one pre-encrypted binary datagram to all discovered/direct peers with minimal overhead.
    public func sendDatagram(_ data: Data) {
        guard !data.isEmpty else { return }
        let targets = lock.withLock { Array(connections.values) }
        guard !targets.isEmpty else { return }
        for conn in targets {
            conn.send(content: data, completion: .contentProcessed { _ in })
        }
    }

    public func stop() {
        stopBrowsingOnly()
        let old = lock.withLock { () -> [NWConnection] in
            let vals = Array(connections.values)
            connections.removeAll()
            return vals
        }
        for conn in old {
            conn.cancel()
        }
        onPeerCountChange(0)
    }

    private func stopBrowsingOnly() {
        let prev = lock.withLock { () -> NWBrowser? in
            let b = browser
            browser = nil
            return b
        }
        prev?.browseResultsChangedHandler = nil
        prev?.cancel()
    }

    private func syncDiscoveredPeers(_ results: Set<NWBrowser.Result>) {
        let expectedHash = lock.withLock { uidHashFilter }
        var validKeys = Set<String>()
        for result in results {
            guard case let .bonjour(txt) = result.metadata else { continue }
            let peerHash = txt["uid_hash"] ?? ""
            if !expectedHash.isEmpty, !peerHash.isEmpty, peerHash != expectedHash {
                continue
            }
            if !expectedHash.isEmpty, peerHash.isEmpty {
                continue
            }
            let key = "\(result.endpoint)"
            validKeys.insert(key)
            _ = openConnectionIfNeeded(key: key, endpoint: result.endpoint)
        }
        let removedAndCount = lock.withLock { () -> ([NWConnection], Int) in
            var removed: [NWConnection] = []
            for (k, conn) in connections where !k.hasPrefix("direct:") && !validKeys.contains(k) {
                removed.append(conn)
                connections.removeValue(forKey: k)
            }
            return (removed, connections.count)
        }
        for conn in removedAndCount.0 {
            conn.cancel()
        }
        onPeerCountChange(removedAndCount.1)
    }

    private func openConnectionIfNeeded(key: String, endpoint: NWEndpoint) -> Int {
        let alreadyExists = lock.withLock { connections[key] != nil }
        if alreadyExists {
            return lock.withLock { connections.count }
        }
        let params = NWParameters.udp
        params.includePeerToPeer = true
        params.serviceClass = .interactiveVideo
        let conn = NWConnection(to: endpoint, using: params)
        conn.stateUpdateHandler = { [weak self, weak conn] state in
            guard let self, let conn else { return }
            if case .failed = state {
                let count = self.lock.withLock { () -> Int in
                    if self.connections[key] === conn {
                        self.connections.removeValue(forKey: key)
                    }
                    return self.connections.count
                }
                self.onPeerCountChange(count)
            }
        }
        let count = lock.withLock { () -> Int in
            connections[key] = conn
            return connections.count
        }
        conn.start(queue: queue)
        return count
    }
}

extension FlightDeckController {
    /// Configures the Rust session's `CockpitFeed` identity and auto-derived key from loaded SMK.
    public func configureCockpitFeedSession() {
        let uid = activeUserId
        let senderId = CockpitFeedDeviceId.loadOrCreate()
        let enabled = cockpitFeedStreamEnabled || cockpitFeedRole == .emitting
        _ = sessionHandle.withSession { session in
            uid.withCString { cUid in
                _ = flightdeck_session_cockpit_feed_configure(session, senderId, cUid, enabled)
            }
        }
        if let hashData = takeSessionData({ _ in
            uid.withCString { cUid in
                flightdeck_cockpit_feed_uid_hash_hex(cUid)
            }
        }), let hashStr = String(data: hashData, encoding: .utf8) {
            cockpitFeedEmitter?.updateUidHashFilter(hashStr)
        }
        refreshCockpitFeedStatus()
    }

    /// Installs an explicit 32-byte session feed key (offline borrowing or automated loopback tests).
    @discardableResult
    public func setCockpitFeedExplicitKey(_ key: Data) -> Bool {
        guard key.count == 32 else { return false }
        let ok = sessionHandle.withSession { session in
            key.withUnsafeBytes { raw in
                flightdeck_session_cockpit_feed_set_key(
                    session,
                    raw.bindMemory(to: UInt8.self).baseAddress,
                    key.count
                )
            }
        } ?? false
        if ok { refreshCockpitFeedStatus() }
        return ok
    }

    /// Enables or disables automatic iPhone/iPad → Vision Pro `CockpitFeed` UDP/AWDL streaming.
    public func setCockpitFeedStreamEnabled(_ enabled: Bool) {
        cockpitFeedStreamEnabled = enabled
        UserDefaults.standard.set(enabled, forKey: Self.cockpitFeedEnabledDefaultsKey)
        if enabled {
            startCockpitFeedEmitter()
        } else {
            stopCockpitFeedEmitter()
        }
        configureCockpitFeedSession()
    }

    /// Starts the peer-to-peer UDP/AWDL emitter (`#if os(iOS)` default, also usable in macOS tests).
    public func startCockpitFeedEmitter(browseBonjour: Bool = true) {
        stopCockpitFeedReceiver()
        let senderId = CockpitFeedDeviceId.loadOrCreate()
        let epoch = CockpitFeedDeviceId.randomNonceEpoch()
        let uid = activeUserId
        let ok = sessionHandle.withSession { session in
            flightdeck_session_cockpit_feed_set_nonce_epoch(session, epoch)
            return uid.withCString { cUid in
                flightdeck_session_cockpit_feed_configure(session, senderId, cUid, true)
            }
        } ?? false
        guard ok else { return }

        let emitter = cockpitFeedEmitter ?? CockpitFeedUdpEmitter { [weak self] count in
            Task { @MainActor [weak self] in
                self?.cockpitFeedPeerCount = count
            }
        }
        cockpitFeedEmitter = emitter
        sessionHandle.setCockpitFeedEmitter(emitter)
        if browseBonjour {
            let hashStr = takeSessionData { _ in
                uid.withCString { flightdeck_cockpit_feed_uid_hash_hex($0) }
            }.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            emitter.startBrowsing(uidHash: hashStr)
        }
        cockpitFeedRole = .emitting
        startCockpitFeedHeartbeatTask()
        refreshCockpitFeedStatus()
    }

    /// Stops the `CockpitFeed` emitter and background heartbeat task.
    public func stopCockpitFeedEmitter() {
        cockpitFeedHeartbeatTask?.cancel()
        cockpitFeedHeartbeatTask = nil
        sessionHandle.setCockpitFeedEmitter(nil)
        cockpitFeedEmitter?.stop()
        cockpitFeedEmitter = nil
        cockpitFeedPeerCount = 0
        if cockpitFeedRole == .emitting {
            cockpitFeedRole = .off
        }
        _ = sessionHandle.withSession { session in
            let uid = activeUserId
            let senderId = CockpitFeedDeviceId.loadOrCreate()
            uid.withCString { cUid in
                _ = flightdeck_session_cockpit_feed_configure(session, senderId, cUid, false)
            }
        }
        refreshCockpitFeedStatus()
    }

    /// Starts the peer-to-peer UDP/AWDL receiver (default on `visionOS`, optional on iOS/macOS).
    public func startCockpitFeedReceiver(port: UInt16 = 0, advertiseBonjour: Bool = true) {
        stopCockpitFeedEmitter()
        configureCockpitFeedSession()
        let uid = activeUserId
        let hashStr = takeSessionData { _ in
            uid.withCString { flightdeck_cockpit_feed_uid_hash_hex($0) }
        }.flatMap { String(data: $0, encoding: .utf8) } ?? ""

        let listener = CockpitFeedUdpListener { [weak self] datagram, rxMonoUs in
            guard let self else { return }
            let nowMs = UInt64(max(CACurrentMediaTime() * 1000.0, 0))
            _ = self.sessionHandle.ingestCockpitFeedDatagram(datagram, nowMonoUs: rxMonoUs, nowMs: nowMs)
        }
        cockpitFeedListener?.stop()
        cockpitFeedListener = listener
        listener.start(port: port, advertiseBonjour: advertiseBonjour, uidHash: hashStr)
        cockpitFeedRole = .receiving
        refreshCockpitFeedStatus()
    }

    /// Stops the `CockpitFeed` receiver.
    public func stopCockpitFeedReceiver() {
        cockpitFeedListener?.stop()
        cockpitFeedListener = nil
        if cockpitFeedRole == .receiving {
            cockpitFeedRole = .off
        }
        refreshCockpitFeedStatus()
    }

    /// Stops both emitter and receiver.
    public func stopCockpitFeed() {
        stopCockpitFeedEmitter()
        stopCockpitFeedReceiver()
    }

    /// Refreshes ``cockpitFeedSummary`` from Rust `flightdeck_session_cockpit_feed_status_json`.
    public func refreshCockpitFeedStatus(nowMs: UInt64? = nil) {
        let ts = nowMs ?? UInt64(max(CACurrentMediaTime() * 1000.0, 0))
        guard let data = takeSessionData({ session in
            flightdeck_session_cockpit_feed_status_json(session, ts)
        }),
        let parsed = try? JSONDecoder().decode(CockpitFeedSummary.self, from: data) else {
            return
        }
        if cockpitFeedSummary != parsed {
            cockpitFeedSummary = parsed
        }
    }

    private func startCockpitFeedHeartbeatTask() {
        cockpitFeedHeartbeatTask?.cancel()
        cockpitFeedHeartbeatTask = Task { [weak self] in
            var tick: UInt64 = 0
            while !Task.isCancelled {
                do {
                    try await Task.sleep(for: .milliseconds(50))
                } catch { return }
                guard let self else { return }
                tick &+= 1
                let nowMonoUs = cockpitFeedNowMonoUs()
                self.sessionHandle.emitCockpitFeedStateIfActive(nowMonoUs: nowMonoUs)
                if tick % 10 == 0 {
                    self.sessionHandle.emitCockpitFeedTrafficIfActive(nowMonoUs: nowMonoUs)
                    self.refreshCockpitFeedStatus()
                }
            }
        }
    }
}
