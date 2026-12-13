import Testing
import FlightDeckKit

@Suite("Screen glance")
struct SvsLookOffsetTests {
    @Test @MainActor
    func dragSupersedesPendingReturn() throws {
        #expect(FlightDeckController.glanceHold == .seconds(3))
        var look = SvsLookOffset()
        look.beginLook()
        look.dragLook(dx: 1000, dy: -500)
        #expect(look.yawDeg == 170 && look.pitchDeg == 35)
        look.endLook(temporary: true, cancelled: false)
        let first = try #require(look.releasedAt)
        look.beginLook()
        look.dragLook(dx: -40, dy: 10)
        look.returnIfCurrent(first)
        #expect(look.isNonDefault && look.releasedAt == nil)
        look.endLook(temporary: true, cancelled: false)
        let last = try #require(look.releasedAt)
        look.returnIfCurrent(last)
        #expect(look == SvsLookOffset())
    }

    @Test
    func cancellationAndPersistentLook() {
        var look = SvsLookOffset()
        look.beginLook()
        look.dragLook(dx: 60, dy: 50)
        look.endLook(temporary: true, cancelled: true)
        #expect(look == SvsLookOffset())
        for auto in [true, false] {
            look.automaticReturn = auto
            look.beginLook()
            look.dragLook(dx: 100, dy: 0)
            look.endLook(temporary: !auto, cancelled: false)
            #expect(look.isNonDefault && look.releasedAt == nil)
            look.reset()
            #expect(!look.isNonDefault && look.automaticReturn == auto)
        }
    }

    @Test
    func springEasesSmoothlyToZeroAndSupportsMidReturnRecaptureAndHysteresis() {
        var target = SvsLookOffset()
        target.beginLook()
        target.dragLook(dx: 120, dy: 0) // ~26.4 deg yaw

        var spring = SvsLookSpringState()
        var prevYaw = 0.0
        for _ in 0..<12 {
            let rendered = spring.step(dt: 1.0 / 60.0, target: target, isDragging: true)
            #expect(rendered.yawDeg >= prevYaw)
            #expect(rendered.yawDeg <= target.yawDeg)
            prevYaw = rendered.yawDeg
        }
        #expect(spring.isGlanceHudActive)

        // Reset target to center and verify smooth monotonic ease back within ~0.45s (27 frames @ 60Hz)
        target.reset()
        var lastYaw = spring.yawDeg
        for _ in 0..<45 {
            let rendered = spring.step(dt: 1.0 / 60.0, target: target, isDragging: false)
            #expect(rendered.yawDeg <= lastYaw)
            #expect(rendered.yawDeg >= 0.0)
            lastYaw = rendered.yawDeg
        }
        #expect(spring.isSettled(against: target))
        #expect(spring.yawDeg == 0.0)
        #expect(!spring.isGlanceHudActive)

        // Verify mid-return captureDisplayed avoids snapping
        var midTarget = SvsLookOffset()
        midTarget.captureDisplayed(yawDeg: 30.0, pitchDeg: 0.0)
        spring.snap(to: midTarget)
        midTarget.reset()
        _ = spring.step(dt: 1.0 / 60.0, target: midTarget, isDragging: false)
        let capturedYaw = spring.yawDeg
        #expect(capturedYaw > 20.0 && capturedYaw < 30.0)
        midTarget.captureDisplayed(yawDeg: spring.yawDeg, pitchDeg: spring.pitchDeg, chaseDistanceMeters: spring.chaseDistanceMeters)
        #expect(abs(midTarget.yawDeg - capturedYaw) < 1e-6)

        // Verify hysteresis bounds: >= 3.5 enters, <= 1.2 exits
        var hSpring = SvsLookSpringState()
        var hTarget = SvsLookOffset()
        hTarget.captureDisplayed(yawDeg: 3.4, pitchDeg: 0.0)
        hSpring.snap(to: hTarget)
        #expect(!hSpring.isGlanceHudActive)
        hTarget.captureDisplayed(yawDeg: 3.6, pitchDeg: 0.0)
        hSpring.snap(to: hTarget)
        #expect(hSpring.isGlanceHudActive)
        hTarget.captureDisplayed(yawDeg: 1.5, pitchDeg: 0.0)
        hSpring.snap(to: hTarget) // snap sets >= 3.5, whereas step maintains hysteresis:
        hTarget.captureDisplayed(yawDeg: 3.6, pitchDeg: 0.0)
        hSpring.snap(to: hTarget)
        hTarget.captureDisplayed(yawDeg: 2.0, pitchDeg: 0.0)
        for _ in 0..<30 { _ = hSpring.step(dt: 1.0 / 60.0, target: hTarget, isDragging: true) }
        #expect(hSpring.isGlanceHudActive)
        hTarget.captureDisplayed(yawDeg: 1.0, pitchDeg: 0.0)
        for _ in 0..<30 { _ = hSpring.step(dt: 1.0 / 60.0, target: hTarget, isDragging: true) }
        #expect(!hSpring.isGlanceHudActive)
    }
}
