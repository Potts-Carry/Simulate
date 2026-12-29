import UIKit

/// The device that the app runs on, as a text calls it.
enum PadDevice {
    /// "iPhone" or "iPad".
    @MainActor static let name = UIDevice.current.model
}
