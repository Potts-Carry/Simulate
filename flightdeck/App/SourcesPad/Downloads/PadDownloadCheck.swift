import FlightDeckKit
import Observation

/// Asking for the list of published editions, with its outcome.
@MainActor
@Observable
final class PadDownloadCheck {
    private(set) var isRunning = false
    private(set) var hasFailed = false

    func run(_ store: AeroDataPackStore) async {
        guard !isRunning else { return }
        isRunning = true
        let before = store.lastCatalogCheckUtc
        await store.refreshRemoteCatalog()
        // The store reports no error. It sets the time of the check only after it got an answer.
        if !Task.isCancelled { hasFailed = store.lastCatalogCheckUtc == before }
        isRunning = false
    }
}
