import Foundation

/// Queue confinement covers both files. No link callback waits for storage.
final class ConnextRecordingQueue: @unchecked Sendable {
    struct Snapshot: Sendable {
        let file: URL?
        let folders: [URL]
        let warning: String?
        let records: UInt64
        let bytes: Int
        let writing: Bool
        let hasSpace: Bool
    }

    private let queue = DispatchQueue(label: "flightdeck.connext.recording", qos: .utility)
    private let writer: ConnextFlightWriter
    private let slots: DispatchSemaphore
    @MainActor private var overflow: Overflow?

    // One small queue item per contiguous burst. The writer never holds this
    // lock while encoding state, computing a digest or touching the disk.
    private final class Overflow: @unchecked Sendable {
        private let lock = NSLock()
        private var count = 0
        private var snapshot: (@Sendable () -> String)?

        func add(_ state: @escaping @Sendable () -> String) -> Bool {
            lock.withLock {
                guard count >= 0 else { return false }
                count += 1
                snapshot = state
                return true
            }
        }

        func take() -> (Int, (@Sendable () -> String)?) {
            lock.withLock {
                defer { count = -1; snapshot = nil }
                return (count, snapshot)
            }
        }
    }
    private let timer: DispatchSourceTimer
    private var folders: [URL] = []
    private var enabled = true

    init(access: ConnextRecordingAccess? = .live, root: URL, capacity: Int = 1024, publish: @escaping @MainActor @Sendable (Snapshot) -> Void) {
        slots = DispatchSemaphore(value: capacity)
        writer = ConnextFlightWriter(access: access, root: root)
        timer = DispatchSource.makeTimerSource(queue: queue)
        timer.schedule(deadline: .now(), repeating: 1, leeway: .milliseconds(50))
        timer.setEventHandler { [weak self] in
            guard let self else { return }
            if self.enabled { self.writer.tick(at: RecordingInstant()) }
            let status = self.snapshot()
            Task { @MainActor in publish(status) }
        }
        timer.resume()
        queue.async { self.folders = self.writer.refreshCatalogue() }
    }

    deinit { timer.cancel() }

    private func snapshot() -> Snapshot {
        if writer.catalogueChanged { folders = writer.refreshCatalogue() }
        return Snapshot(file: writer.file, folders: folders, warning: writer.warning, records: writer.records, bytes: writer.bytes,
                        writing: enabled && writer.writing, hasSpace: writer.hasSpace)
    }

    func connect(at now: RecordingInstant) {
        queue.async {
            self.enabled = true
            self.writer.connect(at: now)
            self.folders = self.writer.refreshCatalogue()
        }
    }

    func disconnect(at now: RecordingInstant, pause: Bool = false) {
        queue.async {
            self.writer.disconnect(at: now)
            self.enabled = !pause
        }
    }

    @MainActor func submit(_ work: @escaping @Sendable (ConnextFlightWriter) -> Void) -> Bool {
        guard slots.wait(timeout: .now()) == .success else { return false }
        overflow = nil
        queue.async {
            defer { self.slots.signal() }
            work(self.writer)
        }
        return true
    }

    @MainActor func drop(at now: RecordingInstant, state: @escaping @Sendable () -> String) {
        if overflow?.add(state) == true { return }
        let burst = Overflow()
        _ = burst.add(state)
        overflow = burst
        queue.async {
            let (count, snapshot) = burst.take()
            self.writer.backlog(at: now, count: count, state: snapshot?())
        }
    }

    func flush() { queue.async { self.writer.flush() } }

    func drain() async -> Snapshot {
        await withCheckedContinuation { continuation in
            queue.async {
                self.writer.flush()
                self.folders = self.writer.refreshCatalogue()
                continuation.resume(returning: self.snapshot())
            }
        }
    }
}
