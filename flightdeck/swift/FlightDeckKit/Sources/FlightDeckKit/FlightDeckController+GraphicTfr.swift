import Foundation

extension FlightDeckController {
    /// Legacy alias delegating to the unified Rust `NotamCoordinator` monitor loop.
    public func monitorGraphicTfrs(online: Bool) async {
        await monitorNotices(online: online)
    }

    /// Legacy alias delegating to unified offline UTC boundary transition evaluation.
    public func advanceGraphicTfrs(at boundary: Int64) async {
        await advanceNotices(at: boundary)
    }
}
