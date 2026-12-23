import Foundation

// MARK: - Deployment profile (the single simulation / research switch)

/// Selects which outside-world features a `FlightDeckXR` build may present.
///
/// Everything a pilot sees falls on one side of a fixed cut:
///
/// - **Cockpit side** (always kept): HWD flight symbology, alerts, the SSI, and control windows.
/// - **Outside-world side**: the real world through passthrough, plus optional imagery layers.
///
/// Synthetic vision (`SVS`) is the only outside-world imagery layer kept in every profile.
/// Simulation-only layers (the fully virtual world and any future display-only simulated scene)
/// exist solely in ``simulationGame`` and disappear together when ``efvsResearch`` is selected,
/// so a research build can never substitute a rendered scene for the real outside view.
public enum XrDeploymentProfile: String, CaseIterable, Identifiable, Sendable {
    /// Simulation game: the fully virtual outside world is allowed and nothing is locked by phase.
    case simulationGame = "simulation"
    /// EFVS / HWD research: real outside view only, with `SVS` as the sole synthetic imagery layer.
    case efvsResearch = "efvs-research"

    public var id: String { rawValue }

    /// Launch argument that selects ``efvsResearch`` for one run.
    public static let researchLaunchArgument = "--efvs-research"
    /// `Info.plist` key that pins the profile for a build (`simulation` or `efvs-research`).
    public static let infoPlistKey = "FlightDeckXrDeploymentProfile"

    /// Resolves the profile; the launch argument wins, then the bundle value, then ``simulationGame``.
    public static func resolve(arguments: [String], bundleValue: String?) -> XrDeploymentProfile {
        if arguments.contains(researchLaunchArgument) {
            return .efvsResearch
        }
        if let bundleValue, let pinned = XrDeploymentProfile(rawValue: bundleValue) {
            return pinned
        }
        return .simulationGame
    }

    /// Whether the outside view may be replaced by a fully virtual world (no passthrough).
    public var allowsVirtualWorld: Bool { self == .simulationGame }

    /// Whether phase-of-flight lockouts also apply while the app is linked to a simulator.
    public var locksPhasesInSimulator: Bool { self == .efvsResearch }
}

/// What fills the view outside the cockpit before any imagery layer is drawn.
public enum XrOutsideWorldBase: String, CaseIterable, Identifiable, Sendable {
    /// Camera passthrough of the real cockpit and outside view (mixed immersion).
    case realWorld = "See-Through"
    /// Fully virtual world with no passthrough (full immersion); simulation only.
    case virtualWorld = "Full VR"

    public var id: String { rawValue }
}

// MARK: - Phase-of-flight profile

/// What the current phase of flight permits and requires of the head-worn presentation.
public struct XrPhaseProfile: Equatable, Sendable {
    /// Debounced phase this profile was derived from.
    public let phase: OwnshipFlightPhase
    /// Whether phase lockouts are enforced (live cockpit, or any link in the research profile).
    public let isEnforced: Bool
    /// Whether head-down setup pages (account, offline packs, link changes) may be opened.
    public let allowsSetupPages: Bool
    /// Whether the opaque planning view may replace the outside view.
    ///
    /// The host enforces this continuously, because planning can also be entered by hand gesture.
    public let allowsOpaquePlanning: Bool
    /// Least-cluttered traffic filter the phase tolerates; a stricter pilot selection is kept.
    public let minimumDeclutter: TrafficXrDeclutterMode
    /// Upper bound on the normalized `SVS` blend over the real world, or `nil` when unlimited.
    public let syntheticVisionBlendLimit: Float?

    /// Normalized blend the `SVS` layer is held to when the real runway environment must dominate.
    public static let naturalVisionBlendLimit: Float = 0.16

    /// Derives the profile for `phase` under the given operating mode and deployment profile.
    public static func resolve(
        phase: OwnshipFlightPhase,
        operatingMode: XrOperatingMode,
        deployment: XrDeploymentProfile
    ) -> XrPhaseProfile {
        let enforced = operatingMode == .liveCockpit || deployment.locksPhasesInSimulator
        let critical: Bool
        let declutter: TrafficXrDeclutterMode
        let blendLimit: Float?
        switch phase {
        case .noOwnshipFix:
            (critical, declutter, blendLimit) = (false, .all, nil)
        case .onGround:
            // Taxi and rollout are flown on the real surface; imagery must not cover it.
            (critical, declutter, blendLimit) = (false, .all, naturalVisionBlendLimit)
        case .enroute:
            (critical, declutter, blendLimit) = (false, .all, nil)
        case .takeoffClimb, .terminalApproach:
            (critical, declutter, blendLimit) = (true, .relevant, nil)
        case .shortFinal:
            (critical, declutter, blendLimit) = (true, .relevant, naturalVisionBlendLimit)
        }
        let airborne = phase != .onGround && phase != .noOwnshipFix
        return XrPhaseProfile(
            phase: phase,
            isEnforced: enforced,
            allowsSetupPages: !(enforced && critical),
            allowsOpaquePlanning: !(enforced && airborne),
            minimumDeclutter: declutter,
            syntheticVisionBlendLimit: enforced ? blendLimit : nil
        )
    }

    /// Returns the pilot's traffic filter, tightened to ``minimumDeclutter`` when it is looser.
    public func effectiveDeclutter(selected: TrafficXrDeclutterMode) -> TrafficXrDeclutterMode {
        Self.rank(selected) >= Self.rank(minimumDeclutter) ? selected : minimumDeclutter
    }

    /// Short annunciation naming the active restriction, or `nil` when nothing is restricted.
    public var restrictionAnnunciation: String? {
        guard isEnforced else { return nil }
        if !allowsSetupPages {
            return "\(phase.badgeText) — SETUP LOCKED"
        }
        if syntheticVisionBlendLimit != nil {
            return "\(phase.badgeText) — SVS LIMITED"
        }
        return nil
    }

    private static func rank(_ mode: TrafficXrDeclutterMode) -> Int {
        switch mode {
        case .all: 0
        case .relevant: 1
        case .threatsOnly: 2
        }
    }
}

/// Debounces the wire phase so one noisy sample cannot flip the presentation.
///
/// A new phase is accepted after it persists for ``dwellSec``. Losing the ownship fix never
/// changes the phase: the last known phase is held until the tracker is reset or a different
/// valid phase is confirmed, because an unknown state must not unlock anything.
public struct XrPhaseTracker: Equatable, Sendable {
    /// Seconds a candidate phase must persist before it replaces the accepted phase.
    public let dwellSec: TimeInterval
    /// Accepted (debounced) phase.
    public private(set) var phase: OwnshipFlightPhase = .noOwnshipFix
    /// Whether ``phase`` is being held across a lost ownship fix.
    public private(set) var isHeld: Bool = false

    private var candidate: OwnshipFlightPhase = .noOwnshipFix
    private var candidateSince: TimeInterval = 0

    /// Creates a tracker with the given dwell (`2 s` by default).
    public init(dwellSec: TimeInterval = 2.0) {
        self.dwellSec = max(dwellSec, 0.0)
    }

    /// Feeds one phase sample at `now` (`seconds`); returns `true` when the accepted phase changed.
    @discardableResult
    public mutating func update(sample: OwnshipFlightPhase, now: TimeInterval) -> Bool {
        if sample == .noOwnshipFix {
            isHeld = phase != .noOwnshipFix
            candidate = phase
            return false
        }
        isHeld = false
        if sample == phase {
            candidate = sample
            return false
        }
        if sample != candidate {
            candidate = sample
            candidateSince = now
        }
        guard now - candidateSince >= dwellSec else { return false }
        phase = sample
        return true
    }

    /// Clears the tracker to the unknown phase (call when a flight session ends).
    public mutating func reset() {
        phase = .noOwnshipFix
        candidate = .noOwnshipFix
        candidateSince = 0
        isHeld = false
    }
}

// MARK: - Outside-world directive (consumed by the render thread)

/// Resolved instruction for the outside-world side of the cut, read once per rendered frame.
///
/// The renderer needs nothing else to decide how much synthetic imagery to draw, so removing a
/// simulation-only layer never touches cockpit-side symbology.
public struct XrOutsideWorldDirective: Equatable, Sendable {
    /// What fills the view outside the cockpit.
    public let base: XrOutsideWorldBase
    /// Whether the pilot has cleared all outside-world imagery (symbology is retained).
    public let imageryCleared: Bool
    /// Phase-imposed upper bound on the normalized `SVS` blend, or `nil` when unlimited.
    public let blendLimit: Float?

    /// Creates a directive; the default is see-through with unlimited `SVS` blend.
    public init(
        base: XrOutsideWorldBase = .realWorld,
        imageryCleared: Bool = false,
        blendLimit: Float? = nil
    ) {
        self.base = base
        self.imageryCleared = imageryCleared
        self.blendLimit = blendLimit
    }

    /// Builds the directive from the pilot's selections and the active phase profile.
    ///
    /// A base the deployment profile forbids falls back to ``XrOutsideWorldBase/realWorld``.
    public static func resolve(
        deployment: XrDeploymentProfile,
        requestedBase: XrOutsideWorldBase,
        imageryCleared: Bool,
        phaseProfile: XrPhaseProfile
    ) -> XrOutsideWorldDirective {
        let base: XrOutsideWorldBase =
            (requestedBase == .virtualWorld && deployment.allowsVirtualWorld) ? .virtualWorld : .realWorld
        return XrOutsideWorldDirective(
            base: base,
            imageryCleared: imageryCleared,
            // The virtual world has no real scene to protect, so no phase limit applies to it.
            blendLimit: base == .realWorld ? phaseProfile.syntheticVisionBlendLimit : nil
        )
    }

    /// Whether the phase limit is currently reducing the pilot's selected blend.
    public func isLimiting(crownTurn: Float) -> Bool {
        guard !imageryCleared, base == .realWorld, let blendLimit else { return false }
        return crownTurn > blendLimit + 1e-4
    }

    /// Final `SVS` terrain opacity for the pilot's normalized blend `crownTurn` (`0...1`).
    ///
    /// Over the real world the result never exceeds ``SvsBlendWeights/maxVirtualOpacity``, which
    /// preserves the passthrough floor. The virtual world is drawn fully opaque.
    public func syntheticVisionOpacity(crownTurn: Float) -> Float {
        if imageryCleared {
            return 0.0
        }
        switch base {
        case .virtualWorld:
            return 1.0
        case .realWorld:
            let turn = crownTurn.isFinite ? min(max(crownTurn, 0.0), 1.0) : 0.0
            let limited = blendLimit.map { min(turn, $0) } ?? turn
            return min(limited, SvsBlendWeights.maxVirtualOpacity)
        }
    }
}

// MARK: - Deck router

/// Lifecycle stage of the head-worn flight presentation.
public enum XrDeckStage: String, Equatable, Sendable {
    /// Only the setup window is shown; no immersive space is open.
    case preflight
    /// The immersive space was requested and has not opened yet.
    case entering
    /// The immersive space is open and rendering.
    case flight
    /// The immersive space is being dismissed.
    case exiting
}

/// Root content of the single control window.
public enum XrDeckPage: String, Equatable, Sendable {
    /// Full setup panel (links, blend, SSI, account, packs).
    case setup
    /// Minimal in-flight bar that keeps the forward view clear.
    case flightBar
    /// In-flight bar with the quick-control rows expanded.
    case flightControls
    /// Full setup panel shown without leaving the immersive space.
    case flightSettings
}

/// Modal page presented over the control window.
public enum XrDeckSheet: String, Equatable, Identifiable, Sendable {
    /// Account and sync.
    case account
    /// Offline data packs.
    case offlinePacks

    public var id: String { rawValue }
}

/// Input to ``XrDeckState/handle(_:)``.
public enum XrDeckEvent: Equatable, Sendable {
    /// The pilot asked to enter the immersive flight view.
    case enterRequested
    /// The system reported the immersive space open (idempotent; dismissed again while exiting).
    case spaceOpened
    /// Opening the immersive space failed or was cancelled.
    case spaceOpenFailed(reason: String)
    /// The immersive space closed for any reason, including a system dismissal (idempotent).
    case spaceClosed
    /// The pilot asked to leave the immersive flight view.
    case exitRequested
    /// The empty-space double-tap gesture asked for the in-flight controls.
    case controlsRequested
    /// The pilot chose a page with an on-window control.
    case pageSelected(XrDeckPage)
    /// The pilot asked for a modal page.
    case sheetRequested(XrDeckSheet)
    /// The modal page was dismissed.
    case sheetDismissed
    /// The debounced phase profile changed.
    case phaseProfileChanged(XrPhaseProfile)
    /// The control window itself was closed.
    case deckWindowClosed
}

/// Side effect the host must perform after ``XrDeckState/handle(_:)``.
public enum XrDeckEffect: Equatable, Sendable {
    /// Open the immersive space, then report ``XrDeckEvent/spaceOpened`` or ``XrDeckEvent/spaceOpenFailed(reason:)``.
    case openImmersiveSpace
    /// Dismiss the immersive space, then report ``XrDeckEvent/spaceClosed``.
    case dismissImmersiveSpace
}

/// Pure router for the control window: every reachable page is a function of this state.
///
/// The stage follows what the system reports (``XrDeckEvent/spaceOpened`` /
/// ``XrDeckEvent/spaceClosed``) rather than what was requested, so a space dismissed by the
/// Digital Crown, by backgrounding, or by an error always lands back on a complete setup page.
public struct XrDeckState: Equatable, Sendable {
    /// Lifecycle stage.
    public private(set) var stage: XrDeckStage = .preflight
    /// Root content of the control window.
    public private(set) var page: XrDeckPage = .setup
    /// Modal page presented over the control window, if any.
    public private(set) var sheet: XrDeckSheet?
    /// Latest phase profile.
    public private(set) var phaseProfile: XrPhaseProfile
    /// Pilot-facing notice for the most recent refused or automatic transition.
    public private(set) var notice: String?

    /// Creates the router on the setup page.
    public init(phaseProfile: XrPhaseProfile) {
        self.phaseProfile = phaseProfile
    }

    /// Whether the immersive flight view is open.
    public var isInFlight: Bool { stage == .flight }

    /// Whether a transition is pending and enter/exit controls should be disabled.
    public var isTransitioning: Bool { stage == .entering || stage == .exiting }

    /// Whether the window currently shows the compact bar rather than a full panel.
    public var isCompact: Bool { page == .flightBar || page == .flightControls }

    /// Whether `sheet` may be opened from the current state.
    public func canPresent(_ sheet: XrDeckSheet) -> Bool {
        switch stage {
        case .preflight: true
        case .flight: page == .flightSettings && phaseProfile.allowsSetupPages
        case .entering, .exiting: false
        }
    }

    /// Applies `event` and returns the effects the host must perform.
    public mutating func handle(_ event: XrDeckEvent) -> [XrDeckEffect] {
        switch event {
        case .enterRequested:
            guard stage == .preflight else { return [] }
            stage = .entering
            sheet = nil
            notice = nil
            return [.openImmersiveSpace]

        case .spaceOpened:
            if stage == .exiting {
                // The space finished opening after an exit was already requested (for example the
                // control window closed while entering), so the earlier dismissal found nothing.
                return [.dismissImmersiveSpace]
            }
            guard stage != .flight else { return [] }
            stage = .flight
            page = .flightBar
            sheet = nil
            notice = nil
            return []

        case let .spaceOpenFailed(reason):
            guard stage == .entering else { return [] }
            landOnSetup(notice: reason)
            return []

        case .spaceClosed:
            guard stage != .preflight else { return [] }
            // A space that closes before it ever reported open is a failed entry, not a clean exit.
            landOnSetup(notice: stage == .entering ? "Flight XR did not open" : nil)
            return []

        case .exitRequested:
            guard stage == .flight else { return [] }
            stage = .exiting
            sheet = nil
            return [.dismissImmersiveSpace]

        case .controlsRequested:
            guard stage == .flight else { return [] }
            page = (page == .flightBar) ? .flightControls : .flightBar
            sheet = nil
            return []

        case let .pageSelected(target):
            return select(target)

        case let .sheetRequested(target):
            if canPresent(target) {
                sheet = target
                notice = nil
            } else if stage == .flight {
                notice = phaseProfile.restrictionAnnunciation ?? "Open Settings first"
            }
            return []

        case .sheetDismissed:
            sheet = nil
            return []

        case let .phaseProfileChanged(profile):
            return apply(profile)

        case .deckWindowClosed:
            sheet = nil
            guard stage == .flight || stage == .entering else { return [] }
            // Without its control window the flight view would have no imagery control left.
            stage = .exiting
            return [.dismissImmersiveSpace]
        }
    }

    private mutating func landOnSetup(notice: String?) {
        stage = .preflight
        page = .setup
        sheet = nil
        self.notice = notice
    }

    private mutating func select(_ target: XrDeckPage) -> [XrDeckEffect] {
        switch (stage, target) {
        case (.flight, .flightBar), (.flight, .flightControls), (.flight, .flightSettings):
            page = target
            if target != .flightSettings {
                sheet = nil
            }
            notice = nil
        case (.preflight, .setup):
            page = .setup
        default:
            // Pages that do not belong to the current stage are unreachable by construction.
            break
        }
        return []
    }

    private mutating func apply(_ profile: XrPhaseProfile) -> [XrDeckEffect] {
        let previous = phaseProfile
        phaseProfile = profile
        guard stage == .flight else { return [] }
        if previous.allowsSetupPages, !profile.allowsSetupPages {
            // Entering a critical phase: clear head-down pages so the forward view is unobstructed.
            if sheet != nil || page == .flightSettings {
                notice = profile.restrictionAnnunciation
            }
            sheet = nil
            if page == .flightSettings {
                page = .flightBar
            }
        }
        return []
    }
}
