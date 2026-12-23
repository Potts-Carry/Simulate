import CoreGraphics
import FlightDeckKit
import Foundation
import Observation

/// Lightweight shared bridge coordinating alerts, tracking-guard resets, SSI state, d-TPP plate
/// texture handoff, immersive-space lifecycle, the outside-world directive, and spatial tap
/// recall between the 90 Hz render thread and SwiftUI controls.
@Observable
final class XrCompositorBridge: @unchecked Sendable {
    var isTrackingDegraded: Bool = false
    var trackingAlertMessage: String?
    /// Incremented on the main actor when the empty-space double-tap asks for in-flight controls.
    var controlsRequest: UInt64 = 0
    var currentSsiMode: XrSsiMode = .hidden
    var ssiOrientationMode: XrSsiOrientationMode = .northUp
    /// Number of live compositor render loops; non-zero means the immersive space really is open.
    ///
    /// Written only on the main actor. The render loop reports its own start and exit, so this
    /// follows system dismissals (Digital Crown, backgrounding, errors) that no button observes.
    private(set) var liveRenderLoopCount: Int = 0

    @ObservationIgnored private let lock = NSLock()
    @ObservationIgnored private var _trackingResetSequence: UInt64 = 0
    @ObservationIgnored private var _showCoAltitudeStems: Bool = false
    @ObservationIgnored private var _showOffAxisCues: Bool = true
    @ObservationIgnored private var _declutterMode: TrafficXrDeclutterMode = .relevant
    @ObservationIgnored private var _plateImage: CGImage?
    @ObservationIgnored private var _plateImageRevision: UInt64 = 0
    @ObservationIgnored private var _styleJson: String?
    @ObservationIgnored private var _styleRevision: UInt64 = 0
    @ObservationIgnored private var _hwdConfig: XrHwdCockpitConfig = XrHwdCockpitConfig()
    @ObservationIgnored private var _outsideWorld = XrOutsideWorldDirective()

    /// Whether a compositor render loop is currently alive.
    var isImmersiveSpaceOpen: Bool { liveRenderLoopCount > 0 }

    /// Called by a render loop as it starts (any thread).
    func noteImmersiveSpaceOpened() {
        Task { @MainActor [weak self] in
            self?.liveRenderLoopCount += 1
        }
    }

    /// Called by a render loop as it exits (any thread).
    func noteImmersiveSpaceClosed() {
        Task { @MainActor [weak self] in
            guard let self else { return }
            self.liveRenderLoopCount = max(self.liveRenderLoopCount - 1, 0)
            if self.liveRenderLoopCount == 0 {
                // Nothing is rendering, so a stale tracking alert must not linger on the setup page.
                self.isTrackingDegraded = false
                self.trackingAlertMessage = nil
                self.currentSsiMode = .hidden
            }
        }
    }

    var trackingResetSequence: UInt64 {
        lock.withLock { _trackingResetSequence }
    }

    var plateImageRevision: UInt64 {
        lock.withLock { _plateImageRevision }
    }

    var styleRevision: UInt64 {
        lock.withLock { _styleRevision }
    }

    func requestTrackingReset() {
        lock.withLock { _trackingResetSequence &+= 1 }
    }

    func publishStyleJson(_ json: String) {
        lock.withLock {
            _styleJson = json
            _styleRevision &+= 1
        }
    }

    func readStyleJson() -> String? {
        lock.withLock { _styleJson }
    }

    func publishHwdConfig(_ config: XrHwdCockpitConfig) {
        lock.withLock { _hwdConfig = config }
    }

    func readHwdConfig() -> XrHwdCockpitConfig {
        lock.withLock { _hwdConfig }
    }

    /// Publishes the outside-world directive read once per rendered frame.
    func publishOutsideWorldDirective(_ directive: XrOutsideWorldDirective) {
        lock.withLock { _outsideWorld = directive }
    }

    func readOutsideWorldDirective() -> XrOutsideWorldDirective {
        lock.withLock { _outsideWorld }
    }

    func publishPinnedPlateImage(_ image: CGImage?) {
        lock.withLock {
            _plateImage = image
            _plateImageRevision &+= 1
        }
    }

    func readPinnedPlateImage() -> CGImage? {
        lock.withLock { _plateImage }
    }

    func syncSymbologyOptions(
        showCoAltitudeStems: Bool,
        showOffAxisCues: Bool,
        declutterMode: TrafficXrDeclutterMode
    ) {
        lock.withLock {
            _showCoAltitudeStems = showCoAltitudeStems
            _showOffAxisCues = showOffAxisCues
            _declutterMode = declutterMode
        }
    }

    func readSymbologyOptions() -> (stems: Bool, offAxis: Bool, declutter: TrafficXrDeclutterMode) {
        lock.withLock { (_showCoAltitudeStems, _showOffAxisCues, _declutterMode) }
    }
}
