import CryptoKit
import Foundation
import Observation
import Testing
@testable import FlightDeckKit

/// The Downloads screens stay smooth while something downloads: progress reaches only the row that
/// shows it, and the published lists are read and sorted away from the main thread.
@Suite("Downloads and the main thread")
@MainActor
struct DownloadsMainThreadTests {
    private final class Changes: @unchecked Sendable {
        var count = 0
    }

    /// How often `body` causes what `read` shows to be drawn again.
    private func redraws(of read: () -> Void, during body: () -> Void) -> Int {
        let changes = Changes()
        withObservationTracking(read) { changes.count += 1 }
        body()
        return changes.count
    }

    private func entry(_ item: AeroDownloadItem, bytes: Int64) -> AeroDownloadQueueEntry {
        AeroDownloadQueueEntry(id: "\(item)", item: item, title: "\(item)", category: "", totalBytes: bytes)
    }

    @Test("Progress of one download redraws neither the other rows nor the lists")
    func progressStaysInItsRow() {
        let activity = AeroDownloadActivity()
        let (running, waiting) = (AeroDownloadItem.sheet("seattle"), AeroDownloadItem.sheet("denver"))
        activity.enqueueEntry(entry(running, bytes: 1_000))
        activity.enqueueEntry(entry(waiting, bytes: 1_000))
        activity[running] = .downloading(0.1)
        activity[waiting] = .queued
        activity.updateEntryProgress(id: "\(running)", fraction: 0.1)

        func progress() {
            activity[running] = .downloading(0.2)
            activity.updateEntryProgress(id: "\(running)", fraction: 0.2)
        }
        #expect(redraws(of: { _ = activity.phase(of: waiting) }, during: progress) == 0)
        #expect(redraws(of: { _ = (activity.items, activity.activeItems, activity.isBusy) }, during: progress) == 0)
        #expect(redraws(of: { _ = (activity.currentTransfers, activity.queuedTransfers) }, during: progress) == 0)
        #expect(redraws(of: { _ = activity.phase(of: running) }) { activity[running] = .downloading(0.3) } == 1)
        #expect(activity.completedBatchBytes == 200)

        #expect(redraws(of: { _ = activity.activeItems }) { activity[running] = nil } == 1)
        #expect(activity.items == [waiting])
        activity[waiting] = .failed("No connection")
        #expect(activity.items == [waiting])
        #expect(activity.activeItems.isEmpty)
    }

    @Test("A fast transfer reports ten times a second, and always its start and its end")
    func progressIsReportedAtAnEasyPace() {
        var gate = AeroProgressGate()
        let start = ContinuousClock.now
        let steps = 10_000
        let admitted = (0...steps).filter { step in
            gate.admits(Double(step) / Double(steps), at: start + .milliseconds(step / 10))
        }
        #expect(admitted.first == 0)
        #expect(admitted.last == steps)
        #expect(admitted.count <= 12)
        let late = gate.admits(0.5, at: start + .seconds(9))
        #expect(!late)
    }

    @Test("A published list is indexed once: current members first, the next edition after them")
    func listingFindsMembers() async throws {
        func sheet(_ id: String, from: String, until: String) -> String {
            let sha = SHA256.hash(data: Data((id + from).utf8)).map { String(format: "%02x", $0) }.joined()
            return """
            {"authority": "faa_vfr_sectional_chartpack", "airac": "x", "effective_on": "\(from)",
             "next_effective_on": "\(until)", "effective_from_utc": "\(from)T09:01:00Z",
             "effective_until_utc": "\(until)T09:01:00Z", "file": "sectional-\(id).chartpack",
             "url": "file:///\(id)", "ipfs_cid": "bafy\(id)\(from)", "size_bytes": 10,
             "sha256_hex": "\(sha)"}
            """
        }
        let list = """
        {"entries": [\(sheet("seattle", from: "2026-10-29", until: "2026-12-24")),
                     \(sheet("denver", from: "2026-10-29", until: "2026-12-24")),
                     \(sheet("seattle", from: "2026-12-24", until: "2027-02-18")),
                     \(sheet("alaska", from: "2026-12-24", until: "2027-02-18"))]}
        """
        let read = await AeroCatalog.List.read(Data(list.utf8), isLive: true)
        #expect(read.entries.count == 4)
        let areLive = read.entries.allSatisfy(\.isFromLiveList)
        #expect(areLive)
        let now = Date(timeIntervalSince1970: 1_796_000_000) // inside the 2026-10-29 cycle
        let catalog = await AeroCatalog.merging([read.entries, read.entries], at: now)
        #expect(catalog.entries.count == 4)
        let sectionals = try #require(catalog.chartSets[.sectional])
        #expect(sectionals.ids == ["alaska", "denver", "seattle"])
        #expect(sectionals.current.map(\.id) == ["denver", "seattle"])
        #expect(sectionals.current("seattle") != sectionals.upcoming("seattle"))
        #expect(sectionals.current("alaska") == nil)
    }

    @Test("A large file is out of the way at once and freed in the background")
    func removalDoesNotWait() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let file = folder.appendingPathComponent("terrain.pmtiles")
        try Data("old".utf8).write(to: file)
        try AeroRemoval.remove(file)
        #expect(!FileManager.default.fileExists(atPath: file.path))
        // A new download can take the name before the old file has been freed.
        try Data("new".utf8).write(to: file)
        #expect(try Data(contentsOf: file) == Data("new".utf8))
        #expect(throws: (any Error).self) { try AeroRemoval.remove(folder.appendingPathComponent("absent")) }
    }
}
