import Foundation

/// Lets through as much progress as an eye can follow. A transfer writes hundreds of times a second,
/// and each report redraws the rows that show it.
struct AeroProgressGate {
    static let interval = Duration.milliseconds(100)
    private var last: (fraction: Double, time: ContinuousClock.Instant)?

    /// Whether to report `fraction` at `now`. The first and the full one always are.
    mutating func admits(_ fraction: Double, at now: ContinuousClock.Instant) -> Bool {
        if let last {
            guard fraction > last.fraction, fraction >= 1 || now - last.time >= Self.interval else { return false }
        }
        last = (fraction, now)
        return true
    }
}

/// Progress-reporting `URLSessionDownloadDelegate` helper that preserves full native download throughput
/// for multi-hundred-megabyte `PMTiles` archives (`1.24 GB` US VFR Sectional).
final class AeroPackStreamDownloader: NSObject, URLSessionDownloadDelegate, @unchecked Sendable {
    private let expectedBytes: Int64
    private let onProgress: @Sendable (Double) -> Void
    private let lock = NSLock()
    private var continuation: CheckedContinuation<URL, Error>?
    private var activeTask: URLSessionDownloadTask?
    private var gate = AeroProgressGate()
    private var stagedFileUrl: URL?

    private static let retryAfterKey = "AeroRetryAfterSeconds"

    /// How long to wait before asking again when `error` is a rate limit (HTTP 429), or `nil` for
    /// any other error. Public gateways answer 429 to a burst of requests, so a queue of downloads
    /// waits and retries the same gateway rather than abandon it.
    static func rateLimitDelay(for error: Error) -> TimeInterval? {
        let nsError = error as NSError
        guard nsError.domain == "AeroDataStore", nsError.code == 429 else { return nil }
        let asked = nsError.userInfo[retryAfterKey] as? Double ?? 3
        return min(max(asked, 1), 30)
    }

    /// The error for an answer with `status`, which came in place of the data.
    static func refusal(status: Int, retryAfter: String?) -> NSError {
        var info: [String: Any] = [NSLocalizedDescriptionKey: "HTTP \(status)"]
        if let seconds = retryAfter.flatMap(Double.init) { info[retryAfterKey] = seconds }
        return NSError(domain: "AeroDataStore", code: status, userInfo: info)
    }

    private init(expectedBytes: Int64, onProgress: @escaping @Sendable (Double) -> Void) {
        self.expectedBytes = expectedBytes
        self.onProgress = onProgress
    }

    static func download(
        from url: URL,
        configuration: URLSessionConfiguration,
        expectedBytes: Int64,
        onProgress: @escaping @Sendable (Double) -> Void
    ) async throws -> URL {
        let delegate = AeroPackStreamDownloader(expectedBytes: expectedBytes, onProgress: onProgress)
        let session = URLSession(configuration: configuration, delegate: delegate, delegateQueue: nil)
        defer { session.finishTasksAndInvalidate() }
        var req = URLRequest(url: url)
        req.setValue("SokolyEFB/0.4 (AeroDataStore)", forHTTPHeaderField: "User-Agent")
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { cont in
                delegate.setContinuation(cont, task: session.downloadTask(with: req))
            }
        } onCancel: {
            delegate.cancelDownload()
        }
    }

    private func setContinuation(_ cont: CheckedContinuation<URL, Error>, task: URLSessionDownloadTask) {
        lock.lock()
        continuation = cont
        activeTask = task
        lock.unlock()
        task.resume()
    }

    private func cancelDownload() {
        lock.lock()
        let task = activeTask
        lock.unlock()
        task?.cancel()
    }

    private func finish(with result: Result<URL, Error>) {
        lock.lock()
        let cont = continuation
        continuation = nil
        activeTask = nil
        lock.unlock()
        cont?.resume(with: result)
    }

    func urlSession(
        _ session: URLSession,
        downloadTask: URLSessionDownloadTask,
        didWriteData bytesWritten: Int64,
        totalBytesWritten: Int64,
        totalBytesExpectedToWrite: Int64
    ) {
        let denom = totalBytesExpectedToWrite > 0 ? totalBytesExpectedToWrite : max(expectedBytes, 1)
        let fraction = min(max(Double(totalBytesWritten) / Double(denom), 0.0), 1.0)
        let isShown = lock.withLock { gate.admits(fraction, at: .now) }
        if isShown { onProgress(fraction) }
    }

    func urlSession(
        _ session: URLSession,
        downloadTask: URLSessionDownloadTask,
        didFinishDownloadingTo location: URL
    ) {
        if let http = downloadTask.response as? HTTPURLResponse {
            if !(200...299).contains(http.statusCode) {
                let retryAfter = http.value(forHTTPHeaderField: "Retry-After")
                finish(with: .failure(Self.refusal(status: http.statusCode, retryAfter: retryAfter)))
                return
            }
            let mime = (http.mimeType ?? "").lowercased()
            if mime.contains("html") {
                finish(with: .failure(NSError(
                    domain: "AeroDataStore",
                    code: 415,
                    userInfo: [NSLocalizedDescriptionKey: "Unexpected HTML response (\(mime)) instead of binary archive"]
                )))
                return
            }
        }
        let copyUrl = FileManager.default.temporaryDirectory
            .appendingPathComponent("aero-dl-\(UUID().uuidString).bin")
        do {
            try FileManager.default.moveItem(at: location, to: copyUrl)
            stagedFileUrl = copyUrl
            finish(with: .success(copyUrl))
        } catch {
            finish(with: .failure(error))
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        if let error {
            finish(with: .failure(error))
        } else if stagedFileUrl == nil {
            finish(with: .failure(NSError(
                domain: "AeroDataStore",
                code: -1,
                userInfo: [NSLocalizedDescriptionKey: "Download completed without file output"]
            )))
        }
    }
}
