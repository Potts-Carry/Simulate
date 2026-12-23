import Foundation

/// Way of writing UTC times in pickers.
enum PadFilingClock {
    /// UTC is written with 24 hours, whatever the device uses for local time.
    static let locale = Locale(identifier: "en_GB")
}
