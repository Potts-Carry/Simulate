import Foundation

/// Chase orbit and first-person head look use separate gesture lifetimes.
public struct SvsLookOffset: Equatable, Sendable {
    public init() {}

    public var automaticReturn = true
    public private(set) var releasedAt: ContinuousClock.Instant?

    public mutating func beginLook() {
        releasedAt = nil
    }

    public mutating func dragLook(dx: Double, dy: Double) {
        yawDeg = min(max(yawDeg + dx * 0.22, -170), 170)
        pitchDeg = min(max(pitchDeg - dy * 0.18, -45), 35)
    }

    public mutating func endLook(temporary: Bool, cancelled: Bool) {
        guard temporary && automaticReturn else { return }
        if cancelled {
            reset()
        } else if yawDeg != 0 || pitchDeg != 0 {
            releasedAt = .now
        }
    }

    public private(set) var yawDeg: Double = 0.0
    public private(set) var pitchDeg: Double = 0.0
    public var chaseDistanceMeters: Double = 220.0

    public var isNonDefault: Bool {
        abs(yawDeg) > 0.5 || abs(pitchDeg) > 0.5 || abs(chaseDistanceMeters - 220.0) > 4.0
    }

    /// A new drag invalidates the previous release even if its timer already fired.
    public mutating func returnIfCurrent(_ release: ContinuousClock.Instant) {
        if automaticReturn && releasedAt == release {
            reset()
        }
    }

    /// Turns the view to a fixed yaw / pitch (a briefing item selected in the SVS). The camera
    /// spring animates the turn; it does not auto-return, so the item stays in view.
    public mutating func look(yawDeg: Double, pitchDeg: Double) {
        releasedAt = nil
        self.yawDeg = min(max(yawDeg, -170.0), 170.0)
        self.pitchDeg = min(max(pitchDeg, -45.0), 35.0)
    }

    public mutating func reset() {
        releasedAt = nil
        yawDeg = 0.0
        pitchDeg = 0.0
        chaseDistanceMeters = 220.0
    }

    /// Captures the currently displayed spring pose when a new drag interrupts an animated return.
    public mutating func captureDisplayed(
        yawDeg: Double,
        pitchDeg: Double,
        chaseDistanceMeters: Double? = nil
    ) {
        self.yawDeg = min(max(yawDeg, -170.0), 170.0)
        self.pitchDeg = min(max(pitchDeg, -45.0), 35.0)
        if let chaseDistanceMeters {
            self.chaseDistanceMeters = min(max(chaseDistanceMeters, 80.0), 900.0)
        }
    }
}

/// Critically damped exponential look-angle spring for EFB SVS FPV/Chase camera motion and
/// flicker-free `Forward <-> Glance` HUD hysteresis (`>= 3.5°` enter, `<= 1.2°` exit).
public struct SvsLookSpringState: Equatable, Sendable {
    public var yawDeg: Double = 0.0
    public var pitchDeg: Double = 0.0
    public var chaseDistanceMeters: Double = 220.0
    public private(set) var isGlanceHudActive: Bool = false

    public init() {}

    public mutating func snap(to offset: SvsLookOffset) {
        yawDeg = offset.yawDeg
        pitchDeg = offset.pitchDeg
        chaseDistanceMeters = offset.chaseDistanceMeters
        isGlanceHudActive = hypot(yawDeg, pitchDeg) >= 3.5
    }

    public mutating func step(dt: Double, target: SvsLookOffset, isDragging: Bool) -> SvsLookOffset {
        let clampedDt = min(max(dt, 0.0), 0.05)
        let tau = isDragging ? 0.028 : 0.085
        let alpha = clampedDt > 0.0 ? (1.0 - exp(-clampedDt / tau)) : 0.0

        yawDeg += (target.yawDeg - yawDeg) * alpha
        pitchDeg += (target.pitchDeg - pitchDeg) * alpha
        chaseDistanceMeters += (target.chaseDistanceMeters - chaseDistanceMeters) * alpha

        if abs(target.yawDeg - yawDeg) < 0.06 {
            yawDeg = target.yawDeg
        }
        if abs(target.pitchDeg - pitchDeg) < 0.06 {
            pitchDeg = target.pitchDeg
        }
        if abs(target.chaseDistanceMeters - chaseDistanceMeters) < 0.25 {
            chaseDistanceMeters = target.chaseDistanceMeters
        }

        let magDeg = hypot(yawDeg, pitchDeg)
        if isGlanceHudActive {
            if magDeg <= 1.2 {
                isGlanceHudActive = false
            }
        } else if magDeg >= 3.5 {
            isGlanceHudActive = true
        }

        var out = target
        out.captureDisplayed(
            yawDeg: yawDeg,
            pitchDeg: pitchDeg,
            chaseDistanceMeters: chaseDistanceMeters
        )
        return out
    }

    public func isSettled(against target: SvsLookOffset) -> Bool {
        abs(target.yawDeg - yawDeg) < 0.06
            && abs(target.pitchDeg - pitchDeg) < 0.06
            && abs(target.chaseDistanceMeters - chaseDistanceMeters) < 0.25
    }
}
