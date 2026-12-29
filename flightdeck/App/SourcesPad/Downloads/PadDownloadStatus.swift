import FlightDeckKit
import Foundation

/// Line below the name of a download: how it stands, and whether that is a problem.
struct PadDownloadStatus {
    let text: String
    var level: PadStatus?

    /// While a download runs, or after it failed. `bytes` is zero when the size is not known.
    init?(_ phase: AeroDownloadPhase?, bytes: Int64) {
        switch phase {
        case nil: return nil
        case .queued: text = bytes > 0 ? "Waiting, \(PadDownloadWords.size(bytes))" : "Waiting"
        case .downloading(let fraction):
            text = bytes > 0
                ? "\(PadDownloadWords.size(Int64(Double(bytes) * fraction))) of \(PadDownloadWords.size(bytes))"
                : "Downloading, \(Int(fraction * 100)) %"
        case .verifying: text = "Checking the file"
        case .failed(let message):
            text = PadDownloadWords.failure(message)
            level = .caution
        }
    }

    init(text: String, level: PadStatus? = nil) {
        self.text = text
        self.level = level
    }
}

/// Writes sizes, dates and failures the same way on every download screen.
enum PadDownloadWords {
    static func size(_ bytes: Int64) -> String {
        let formatter = ByteCountFormatter()
        formatter.countStyle = .file
        formatter.allowsNonnumericFormatting = false
        return formatter.string(fromByteCount: bytes)
    }

    /// Space on the device, of which nobody needs to know the last megabytes.
    static func room(_ bytes: Int64) -> String {
        let step: Int64 = bytes >= 10_000_000_000 ? 1_000_000_000 : 100_000_000
        return size(bytes >= step ? bytes / step * step : bytes)
    }

    static func day(_ date: Date) -> String {
        date.formatted(.dateTime.day().month(.abbreviated))
    }

    /// The store reports a failure as text for the log. Without a connection it is long and says little.
    static func failure(_ message: String) -> String {
        message.hasPrefix("Offline") ? "Not downloaded. The service did not answer." : "Failed: \(message)"
    }
}
