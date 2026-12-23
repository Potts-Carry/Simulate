import FlightDeckKit
import Foundation
import Observation
import QuartzCore

/// Main-actor owner of the `FlightDeckXR` presentation state.
///
/// Holds the pure ``XrDeckState`` router, the debounced phase of flight, and the pilot's
/// outside-world selections, and turns them into the single ``XrOutsideWorldDirective`` the
/// render thread reads. Views send events here and never track "is the space open" themselves.
@MainActor
@Observable
final class XrDeckModel {
    /// Deployment profile fixed at launch (simulation game or EFVS research).
    let deployment: XrDeploymentProfile
    /// Whether this OS can composite the Metal layer over passthrough (mixed immersion).
    let supportsRealWorldBase: Bool

    /// Router state: stage, page, modal page, phase profile, and pilot notice.
    private(set) var state: XrDeckState
    /// Outside-world base the pilot asked for; see ``effectiveBase`` for what is actually shown.
    var requestedBase: XrOutsideWorldBase
    /// One-touch imagery clear: removes all outside-world imagery and keeps flight symbology.
    var imageryCleared: Bool = false
    /// Whether the control window is currently on screen.
    var isDeckWindowVisible: Bool = false

    @ObservationIgnored private var phaseTracker = XrPhaseTracker()
    @ObservationIgnored private var lastSpaceOpen = false
    @ObservationIgnored private var lastOperatingMode: XrOperatingMode?
    @ObservationIgnored private var lastDirective: XrOutsideWorldDirective?

    init(arguments: [String] = ProcessInfo.processInfo.arguments) {
        let deployment = XrDeploymentProfile.resolve(
            arguments: arguments,
            bundleValue: Bundle.main.object(forInfoDictionaryKey: XrDeploymentProfile.infoPlistKey) as? String
        )
        self.deployment = deployment
        let seeThrough = Self.osSupportsRealWorldBase()
        supportsRealWorldBase = seeThrough
        requestedBase = seeThrough ? .realWorld : .virtualWorld
        state = XrDeckState(
            phaseProfile: XrPhaseProfile.resolve(
                phase: .noOwnshipFix,
                operatingMode: .liveCockpit,
                deployment: deployment
            )
        )
    }

    private static func osSupportsRealWorldBase() -> Bool {
        if #available(visionOS 26.0, *) {
            return true
        }
        return false
    }

    /// Outside-world base actually presented after applying OS support and the deployment profile.
    var effectiveBase: XrOutsideWorldBase {
        if !supportsRealWorldBase {
            return .virtualWorld
        }
        return (requestedBase == .virtualWorld && deployment.allowsVirtualWorld) ? .virtualWorld : .realWorld
    }

    /// Bases the pilot may choose between on this OS and deployment profile.
    var selectableBases: [XrOutsideWorldBase] {
        var bases: [XrOutsideWorldBase] = []
        if supportsRealWorldBase {
            bases.append(.realWorld)
        }
        if deployment.allowsVirtualWorld {
            bases.append(.virtualWorld)
        }
        return bases
    }

    /// Why the flight view cannot be entered at all, or `nil` when it can.
    var entryBlockedReason: String? {
        selectableBases.isEmpty ? "See-through flight view requires visionOS 26 or later" : nil
    }

    /// Debounced phase of flight.
    var phase: OwnshipFlightPhase { phaseTracker.phase }

    /// Applies `event` to the router and returns the effects the calling view must perform.
    func send(_ event: XrDeckEvent) -> [XrDeckEffect] {
        var next = state
        let effects = next.handle(event)
        let landedOnSetup = state.stage != .preflight && next.stage == .preflight
        if next != state {
            state = next
        }
        if landedOnSetup {
            // A new flight starts with imagery on and no phase carried over from the last one.
            // Imagery stays as the pilot set it until the flight view has really closed.
            imageryCleared = false
            phaseTracker.reset()
            // Forces the next tick to re-derive the profile, so no lock outlives its phase.
            lastOperatingMode = nil
        }
        return effects
    }

    /// Follows the render loop's own report of whether the immersive space exists.
    ///
    /// Returns the effects the calling view must perform.
    func reconcile(spaceOpen: Bool) -> [XrDeckEffect] {
        defer { lastSpaceOpen = spaceOpen }
        if spaceOpen, !lastSpaceOpen || state.stage == .preflight {
            // Also adopts a space that is open while the router believes it is not.
            return send(.spaceOpened)
        } else if !spaceOpen, lastSpaceOpen || state.stage == .exiting {
            return send(.spaceClosed)
        }
        return []
    }

    /// Periodic step: debounces the phase, then republishes the directive and traffic filter.
    ///
    /// Returns the effects the calling view must perform.
    func tick(controller: FlightDeckController, bridge: XrCompositorBridge) -> [XrDeckEffect] {
        var effects = reconcile(spaceOpen: bridge.isImmersiveSpaceOpen)

        let sample = (controller.liveRenderFrame ?? controller.latestFrame)?.ownshipPhase ?? .noOwnshipFix
        let phaseChanged = phaseTracker.update(sample: sample, now: CACurrentMediaTime())
        let mode = controller.xrOperatingMode
        if phaseChanged || mode != lastOperatingMode {
            lastOperatingMode = mode
            let profile = XrPhaseProfile.resolve(
                phase: phaseTracker.phase,
                operatingMode: mode,
                deployment: deployment
            )
            if profile != state.phaseProfile {
                effects += send(.phaseProfileChanged(profile))
            }
        }
        let profile = state.phaseProfile

        // Planning can also be entered by hand gesture, so the phase rule is enforced here.
        if !profile.allowsOpaquePlanning, bridge.currentSsiMode == .vrPlanning {
            _ = controller.applySsiIntent(.setMode(.floatingGlobe))
        }

        let directive = currentDirective()
        if directive != lastDirective {
            lastDirective = directive
            bridge.publishOutsideWorldDirective(directive)
        }

        bridge.syncSymbologyOptions(
            showCoAltitudeStems: controller.showCoAltitudeStems,
            showOffAxisCues: controller.showOffAxisTargetCues,
            declutterMode: profile.effectiveDeclutter(selected: controller.xrDeclutterMode)
        )
        return effects
    }

    /// Whether the phase limit is reducing the pilot's selected `SVS` blend right now.
    func isBlendLimited(crownTurn: Float) -> Bool {
        currentDirective().isLimiting(crownTurn: crownTurn)
    }

    private func currentDirective() -> XrOutsideWorldDirective {
        XrOutsideWorldDirective.resolve(
            deployment: deployment,
            requestedBase: effectiveBase,
            imageryCleared: imageryCleared,
            phaseProfile: state.phaseProfile
        )
    }
}
