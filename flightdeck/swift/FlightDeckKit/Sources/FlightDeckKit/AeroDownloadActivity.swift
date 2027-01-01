import Foundation
import Observation

/// One item in the Downloads queue (a product edition or a chart-set member). Each is observed by
/// itself, so its progress redraws the rows that show it and nothing else.
@MainActor
@Observable
public final class AeroDownloadQueueEntry: Identifiable {
    public nonisolated let id: String
    public nonisolated let item: AeroDownloadItem
    public nonisolated let title: String
    public nonisolated let category: String
    public nonisolated let editionLabel: String?
    public nonisolated let totalBytes: Int64
    public internal(set) var completedBytes: Int64 = 0
    public internal(set) var phase: AeroDownloadPhase {
        didSet { noteRunning() }
    }
    /// Whether it transfers or is checked. Lists go by this, since `phase` changes with the progress.
    public private(set) var isRunning = false

    public init(
        id: String,
        item: AeroDownloadItem,
        title: String,
        category: String,
        editionLabel: String? = nil,
        totalBytes: Int64,
        phase: AeroDownloadPhase = .queued
    ) {
        self.id = id
        self.item = item
        self.title = title
        self.category = category
        self.editionLabel = editionLabel
        self.totalBytes = max(totalBytes, 0)
        self.phase = phase
        noteRunning()
    }

    public var fraction: Double {
        switch phase {
        case .queued, .failed: 0
        case .downloading(let value): min(max(value, 0), 1)
        case .verifying: 1
        }
    }

    private func noteRunning() {
        let now = switch phase {
        case .downloading, .verifying: true
        case .queued, .failed: false
        }
        if isRunning != now { isRunning = now }
    }
}

/// Download progress of every item, observed by the Downloads screens.
@MainActor
@Observable
public final class AeroDownloadActivity {
    /// How one item stands, observed by itself.
    @MainActor
    @Observable
    final class Slot {
        fileprivate(set) var phase: AeroDownloadPhase?
    }

    @ObservationIgnored private var slots: [AeroDownloadItem: Slot] = [:]
    /// Items with a phase. Like ``activeItems`` it changes when an item starts or ends, not with
    /// its progress.
    public private(set) var items: Set<AeroDownloadItem> = []
    /// Items that wait or are in progress.
    public private(set) var activeItems: Set<AeroDownloadItem> = []
    /// Unified FIFO queue of active and waiting transfers across products and chart sets.
    public internal(set) var queueEntries: [AeroDownloadQueueEntry] = []
    /// Total bytes across the active download batch (products + chart-set sheets).
    public internal(set) var totalBatchBytes: Int64 = 0
    /// Completed bytes across the active download batch.
    public internal(set) var completedBatchBytes: Int64 = 0
    /// Total number of items in the active batch.
    public internal(set) var totalBatchItems: Int = 0
    /// Number of finished items in the active batch.
    public internal(set) var completedBatchItems: Int = 0

    /// Creates an empty activity record.
    public init() {}

    /// The phase of `item`, or `nil` when idle.
    public func phase(of item: AeroDownloadItem) -> AeroDownloadPhase? {
        slot(of: item).phase
    }

    /// The phase of `item`, or `nil` when idle.
    subscript(item: AeroDownloadItem) -> AeroDownloadPhase? {
        get { phase(of: item) }
        set {
            let slot = slot(of: item)
            if slot.phase != newValue { slot.phase = newValue }
            if items.contains(item) != (newValue != nil) { items.formSymmetricDifference([item]) }
            if activeItems.contains(item) != (newValue?.isActive == true) {
                activeItems.formSymmetricDifference([item])
            }
        }
    }

    private func slot(of item: AeroDownloadItem) -> Slot {
        if let known = slots[item] { return known }
        let slot = Slot()
        slots[item] = slot
        return slot
    }

    /// Whether any item is queued or in progress.
    public var isBusy: Bool {
        !activeItems.isEmpty || !queueEntries.isEmpty
    }

    /// Overall monotonic progress across the entire batch, from 0 to 1.
    public var overallFraction: Double {
        if totalBatchBytes > 0 {
            return min(max(Double(completedBatchBytes) / Double(totalBatchBytes), 0), 1)
        }
        if totalBatchItems > 0 {
            return min(max(Double(completedBatchItems) / Double(totalBatchItems), 0), 1)
        }
        return 0
    }

    /// Transfers currently downloading or verifying.
    public var currentTransfers: [AeroDownloadQueueEntry] {
        queueEntries.filter(\.isRunning)
    }

    /// Transfers waiting behind the active item(s).
    public var queuedTransfers: [AeroDownloadQueueEntry] {
        queueEntries.filter { !$0.isRunning }
    }

    /// Estimated bytes remaining in the active batch.
    public var remainingBytes: Int64 {
        max(totalBatchBytes - completedBatchBytes, 0)
    }

    /// Bytes of every sheet added to the queue since it was last empty.
    public internal(set) var sheetQueueBytesTotal: Int64 = 0
    /// Bytes of the queued sheets already installed, plus the transferred part of the current one.
    public internal(set) var sheetQueueBytesDone: Int64 = 0

    /// Progress across the whole sheet queue, from 0 to 1.
    public var sheetQueueFraction: Double {
        sheetQueueBytesTotal > 0 ? min(Double(sheetQueueBytesDone) / Double(sheetQueueBytesTotal), 1) : 0
    }

    /// Bytes of the sheet in transfer that are already counted in ``sheetQueueBytesDone``.
    var sheetBytesInFlight: Int64 = 0

    func resetSheetQueueProgress() {
        sheetQueueBytesTotal = 0
        sheetQueueBytesDone = 0
        sheetBytesInFlight = 0
    }

    func enqueueEntry(_ entry: AeroDownloadQueueEntry) {
        guard !queueEntries.contains(where: { $0.id == entry.id }) else { return }
        queueEntries.append(entry)
        totalBatchBytes += entry.totalBytes
        totalBatchItems += 1
    }

    func updateEntryProgress(id: String, fraction: Double) {
        guard let entry = queueEntries.first(where: { $0.id == id }) else { return }
        let clamped = min(max(fraction, 0), 1)
        let total = entry.totalBytes
        let done = min(max(Int64(Double(total) * clamped), entry.completedBytes), total)
        completedBatchBytes += done - entry.completedBytes
        entry.completedBytes = done
        entry.phase = clamped >= 0.999 ? .verifying : .downloading(clamped)
    }

    func markEntryVerifying(id: String) {
        guard let entry = queueEntries.first(where: { $0.id == id }) else { return }
        completedBatchBytes += max(entry.totalBytes - entry.completedBytes, 0)
        entry.completedBytes = entry.totalBytes
        entry.phase = .verifying
    }

    func finishEntry(id: String) {
        if let idx = queueEntries.firstIndex(where: { $0.id == id }) {
            let entry = queueEntries.remove(at: idx)
            let delta = max(entry.totalBytes - entry.completedBytes, 0)
            completedBatchBytes += delta
            completedBatchItems += 1
        }
        resetBatchIfIdle()
    }

    func cancelEntry(id: String) {
        if let idx = queueEntries.firstIndex(where: { $0.id == id }) {
            let entry = queueEntries.remove(at: idx)
            totalBatchBytes = max(totalBatchBytes - entry.totalBytes, 0)
            completedBatchBytes = max(completedBatchBytes - entry.completedBytes, 0)
            totalBatchItems = max(totalBatchItems - 1, completedBatchItems)
        }
        resetBatchIfIdle()
    }

    func resetBatchIfIdle() {
        guard !isBusy, totalBatchItems > 0 || totalBatchBytes > 0 else { return }
        totalBatchBytes = 0
        completedBatchBytes = 0
        totalBatchItems = 0
        completedBatchItems = 0
    }
}
