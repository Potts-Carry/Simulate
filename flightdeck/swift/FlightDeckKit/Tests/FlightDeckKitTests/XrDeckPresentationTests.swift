import Testing
@testable import FlightDeckKit

@Suite("XR deck router, phase-of-flight profile & outside-world directive")
struct XrDeckPresentationTests {
    private func live(_ phase: OwnshipFlightPhase) -> XrPhaseProfile {
        XrPhaseProfile.resolve(phase: phase, operatingMode: .liveCockpit, deployment: .simulationGame)
    }

    private func sim(_ phase: OwnshipFlightPhase) -> XrPhaseProfile {
        XrPhaseProfile.resolve(phase: phase, operatingMode: .simulator, deployment: .simulationGame)
    }

    @Test("Live cockpit locks setup in critical phases and planning whenever airborne")
    func liveCockpitPhaseLocks() {
        #expect(live(.onGround).allowsSetupPages && live(.onGround).allowsOpaquePlanning)
        #expect(!live(.takeoffClimb).allowsSetupPages)
        #expect(live(.enroute).allowsSetupPages && !live(.enroute).allowsOpaquePlanning)
        #expect(!live(.terminalApproach).allowsSetupPages && !live(.shortFinal).allowsSetupPages)
        #expect(live(.shortFinal).syntheticVisionBlendLimit == XrPhaseProfile.naturalVisionBlendLimit)
        #expect(live(.shortFinal).restrictionAnnunciation != nil)
    }

    @Test("Simulator link is unlocked in the game profile and locked in the research profile")
    func simulatorLocksFollowDeployment() {
        #expect(sim(.takeoffClimb).allowsSetupPages && sim(.shortFinal).allowsOpaquePlanning)
        #expect(sim(.shortFinal).syntheticVisionBlendLimit == nil)
        #expect(sim(.shortFinal).restrictionAnnunciation == nil)
        let research = XrPhaseProfile.resolve(
            phase: .shortFinal, operatingMode: .simulator, deployment: .efvsResearch
        )
        #expect(!research.allowsSetupPages && research.syntheticVisionBlendLimit != nil)
    }

    @Test("Phase tightens a loose traffic filter and keeps a stricter pilot choice")
    func declutterFloor() {
        #expect(live(.shortFinal).effectiveDeclutter(selected: .all) == .relevant)
        #expect(live(.shortFinal).effectiveDeclutter(selected: .threatsOnly) == .threatsOnly)
        #expect(live(.enroute).effectiveDeclutter(selected: .all) == .all)
    }

    @Test("Research profile never presents the virtual world and keeps the passthrough floor")
    func researchDirective() {
        let directive = XrOutsideWorldDirective.resolve(
            deployment: .efvsResearch, requestedBase: .virtualWorld,
            imageryCleared: false, phaseProfile: live(.enroute)
        )
        #expect(directive.base == .realWorld)
        #expect(directive.syntheticVisionOpacity(crownTurn: 1.0) == SvsBlendWeights.maxVirtualOpacity)
    }

    @Test("Directive applies the phase limit only over the real world; clear wins over everything")
    func directiveOpacity() {
        let seeThrough = XrOutsideWorldDirective.resolve(
            deployment: .simulationGame, requestedBase: .realWorld,
            imageryCleared: false, phaseProfile: live(.shortFinal)
        )
        #expect(seeThrough.syntheticVisionOpacity(crownTurn: 0.8) == XrPhaseProfile.naturalVisionBlendLimit)
        #expect(seeThrough.isLimiting(crownTurn: 0.8) && !seeThrough.isLimiting(crownTurn: 0.1))
        let virtual = XrOutsideWorldDirective.resolve(
            deployment: .simulationGame, requestedBase: .virtualWorld,
            imageryCleared: false, phaseProfile: live(.shortFinal)
        )
        #expect(virtual.syntheticVisionOpacity(crownTurn: 0.1) == 1.0 && !virtual.isLimiting(crownTurn: 1.0))
        #expect(XrOutsideWorldDirective(imageryCleared: true).syntheticVisionOpacity(crownTurn: 1.0) == 0.0)
        #expect(XrOutsideWorldDirective().syntheticVisionOpacity(crownTurn: .nan) == 0.0)
    }

    @Test("Phase tracker needs a full dwell and holds the phase across a lost fix")
    func phaseTracker() {
        var tracker = XrPhaseTracker()
        let changed1 = tracker.update(sample: .enroute, now: 10.0)
        #expect(!changed1)
        let changed2 = tracker.update(sample: .enroute, now: 12.0)
        #expect(changed2)
        let changed3 = tracker.update(sample: .shortFinal, now: 13.0)
        #expect(!changed3)
        let changed4 = tracker.update(sample: .enroute, now: 13.5)
        #expect(!changed4)
        let changed5 = tracker.update(sample: .shortFinal, now: 15.2)
        #expect(!changed5)
        #expect(tracker.phase == .enroute)
        let changed6 = tracker.update(sample: .noOwnshipFix, now: 16.0)
        #expect(!changed6)
        #expect(tracker.phase == .enroute && tracker.isHeld)
        tracker.reset()
        #expect(tracker.phase == .noOwnshipFix && !tracker.isHeld)
    }

    @Test("Router reaches every page only from its own stage")
    func routerPages() {
        var state = XrDeckState(phaseProfile: live(.onGround))
        let a7 = state.handle(.pageSelected(.flightBar))
        #expect(a7.isEmpty && state.page == .setup)
        _ = state.handle(.sheetRequested(.account))
        #expect(state.sheet == .account)
        let effects8 = state.handle(.enterRequested)
        #expect(effects8 == [.openImmersiveSpace])
        #expect(state.stage == .entering && state.sheet == nil)
        let a9 = state.handle(.enterRequested)
        #expect(a9.isEmpty)
        _ = state.handle(.spaceOpened)
        #expect(state.stage == .flight && state.page == .flightBar)
        _ = state.handle(.sheetRequested(.account))
        #expect(state.sheet == nil && state.notice != nil)
        _ = state.handle(.controlsRequested)
        #expect(state.page == .flightControls)
        _ = state.handle(.pageSelected(.flightSettings))
        _ = state.handle(.sheetRequested(.offlinePacks))
        #expect(state.sheet == .offlinePacks)
    }

    @Test("Entering a critical phase clears head-down pages and keeps settings reachable")
    func criticalPhaseCollapse() {
        var state = XrDeckState(phaseProfile: live(.onGround))
        _ = state.handle(.enterRequested)
        _ = state.handle(.spaceOpened)
        _ = state.handle(.pageSelected(.flightSettings))
        _ = state.handle(.sheetRequested(.offlinePacks))
        _ = state.handle(.phaseProfileChanged(live(.takeoffClimb)))
        #expect(state.sheet == nil && state.page == .flightBar && state.notice != nil)
        _ = state.handle(.pageSelected(.flightSettings))
        #expect(state.page == .flightSettings && !state.canPresent(.account))
    }

    @Test("Any close of the immersive space lands on the setup page")
    func closeAlwaysLandsOnSetup() {
        var state = XrDeckState(phaseProfile: live(.onGround))
        _ = state.handle(.enterRequested)
        _ = state.handle(.spaceOpened)
        _ = state.handle(.spaceClosed)
        #expect(state.stage == .preflight && state.page == .setup && state.notice == nil)
        let a10 = state.handle(.spaceClosed)
        let b10 = state.handle(.exitRequested)
        #expect(a10.isEmpty && b10.isEmpty)

        _ = state.handle(.enterRequested)
        _ = state.handle(.spaceOpenFailed(reason: "x"))
        #expect(state.stage == .preflight && state.notice == "x")

        _ = state.handle(.enterRequested)
        _ = state.handle(.spaceClosed)
        #expect(state.stage == .preflight && state.notice != nil)

        _ = state.handle(.enterRequested)
        _ = state.handle(.spaceOpened)
        let effects11 = state.handle(.deckWindowClosed)
        #expect(effects11 == [.dismissImmersiveSpace])
        _ = state.handle(.spaceClosed)
        #expect(state.stage == .preflight && state.page == .setup)
    }

    @Test("A space that opens after the window closed is dismissed again")
    func lateOpenAfterWindowCloseIsDismissed() {
        var state = XrDeckState(phaseProfile: live(.onGround))
        _ = state.handle(.enterRequested)
        let closed = state.handle(.deckWindowClosed)
        #expect(closed == [.dismissImmersiveSpace] && state.stage == .exiting)
        let lateOpen = state.handle(.spaceOpened)
        #expect(lateOpen == [.dismissImmersiveSpace] && state.stage == .exiting)
        _ = state.handle(.spaceClosed)
        #expect(state.stage == .preflight && state.page == .setup && state.notice == nil)
    }

    @Test("Deployment profile resolves from the launch argument, then the bundle value")
    func deploymentResolution() {
        #expect(XrDeploymentProfile.resolve(arguments: ["--efvs-research"], bundleValue: nil) == .efvsResearch)
        #expect(XrDeploymentProfile.resolve(arguments: [], bundleValue: "efvs-research") == .efvsResearch)
        #expect(XrDeploymentProfile.resolve(arguments: [], bundleValue: "junk") == .simulationGame)
        #expect(!XrDeploymentProfile.efvsResearch.allowsVirtualWorld)
    }
}
