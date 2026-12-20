import ARKit
import Foundation
import simd

/// Interpreted hand-tracking gesture emitted once per frame for `SSI` & `VR Planning`.
enum XrHandGestureEvent: Sendable {
    case pinchZoom(factor: Float)
    case twoHandRotate(deltaYawDeg: Float)
    case endRotateGesture
    case twoHandTilt(deltaTiltDeg: Float)
    case endTiltGesture
    case panGeo(deltaEastM: Float, deltaNorthM: Float)
    case tapWorld(originWorld: SIMD3<Float>, directionWorld: SIMD3<Float>)
    case toggleVrPlanning
}

/// Optional `ARKit` `HandTrackingProvider` wrapper running alongside `WorldTrackingProvider`.
/// Gracefully degrades to no-op if hand tracking is unsupported or denied.
final class XrHandTracker: @unchecked Sendable {
    struct HandPinchState {
        var tracked: Bool = false
        var isPinching: Bool = false
        var position: SIMD3<Float> = .zero
        var pinchStartPos: SIMD3<Float> = .zero
        var pinchStartTime: CFTimeInterval = 0
        var maxDisplacement: Float = 0
    }

    private static let pinchEngageMeters: Float = 0.022
    private static let pinchReleaseMeters: Float = 0.032
    private static let tapMaxDurationSec: CFTimeInterval = 0.30
    private static let tapMaxDisplacementMeters: Float = 0.028
    private static let rimToggleMarginMeters: Float = 0.045

    private let lock = NSLock()
    private var left = HandPinchState()
    private var right = HandPinchState()
    private var lastTwoHandDistance: Float?
    private var smoothedZoomRatio: Float = 1.0
    private var lastTwoHandAngle: Float?
    private var lastTwoHandMidpoint: SIMD3<Float>?
    private var wasBothPinching: Bool = false
    private var lastSingleHandPos: SIMD3<Float>?

    let provider: HandTrackingProvider? = HandTrackingProvider.isSupported ? HandTrackingProvider() : nil

    /// Polls latest hand anchors from `HandTrackingProvider` and emits semantic gestures plus
    /// whether either hand is currently actively pinching/manipulating.
    func poll(
        nowTime: CFTimeInterval,
        ssiCenterWorld: SIMD3<Float>,
        ssiRadiusM: Float,
        ssiOrientation: simd_quatf,
        qSsiFaceUnrotated: simd_quatf,
        isVrPlanning: Bool,
        metersPerWorldMeter: Double,
        headForwardWorld: SIMD3<Float>,
        headPositionWorld: SIMD3<Float>
    ) -> (events: [XrHandGestureEvent], hasActiveHandInteraction: Bool) {
        guard let provider, provider.state == .running else { return ([], false) }
        let latest = provider.latestAnchors
        return lock.withLock {
            var events: [XrHandGestureEvent] = []
            let wasLeftPinch = left.isPinching
            let wasRightPinch = right.isPinching

            updateHand(&left, anchor: latest.leftHand, nowTime: nowTime)
            updateHand(&right, anchor: latest.rightHand, nowTime: nowTime)

            let bothPinching = left.isPinching && right.isPinching
            let anyPinching = left.isPinching || right.isPinching
            let worldToSsiLocal = ssiOrientation.inverse
            if bothPinching {
                let delta = right.position - left.position
                let dist = simd_length(delta)
                // Project two-hand twist onto the SSI face normal plane (+X East, +Z South).
                let localDelta = worldToSsiLocal.act(delta)
                let angle = atan2f(-localDelta.z, localDelta.x)
                if let prevDist = lastTwoHandDistance, prevDist > 0.03, dist > 0.03 {
                    let rawRatio = min(max(dist / prevDist, 0.85), 1.18)
                    // Smooth logarithmic EMA dampening for butter-smooth d-TPP <-> whole-Earth pinch zoom.
                    smoothedZoomRatio = smoothedZoomRatio * 0.55 + powf(rawRatio, 1.15) * 0.45
                    if abs(smoothedZoomRatio - 1.0) > 0.005 {
                        events.append(.pinchZoom(factor: smoothedZoomRatio))
                    }
                } else {
                    smoothedZoomRatio = 1.0
                }
                if let prevAngle = lastTwoHandAngle {
                    var dAngle = angle - prevAngle
                    if dAngle > .pi { dAngle -= 2.0 * .pi }
                    if dAngle < -.pi { dAngle += 2.0 * .pi }
                    if abs(dAngle) > 0.005 {
                        events.append(.twoHandRotate(deltaYawDeg: dAngle * (180.0 / .pi)))
                    }
                }
                let mid = (left.position + right.position) * 0.5
                if let prevMid = lastTwoHandMidpoint {
                    let dpMid = mid - prevMid
                    let localDpMid = qSsiFaceUnrotated.inverse.act(dpMid)
                    let deltaFaceUpM = -localDpMid.z
                    let deltaTiltDeg = deltaFaceUpM * 260.0
                    if abs(deltaTiltDeg) > 0.25 {
                        events.append(.twoHandTilt(deltaTiltDeg: deltaTiltDeg))
                    }
                }
                wasBothPinching = true
                lastTwoHandDistance = dist
                lastTwoHandAngle = angle
                lastTwoHandMidpoint = mid
                lastSingleHandPos = nil
                return (events, true)
            }
            if wasBothPinching {
                events.append(.endRotateGesture)
                events.append(.endTiltGesture)
                wasBothPinching = false
            }
            lastTwoHandDistance = nil
            smoothedZoomRatio = 1.0
            lastTwoHandAngle = nil
            lastTwoHandMidpoint = nil

            let activeHand: HandPinchState? = left.isPinching ? left : (right.isPinching ? right : nil)
            if let hand = activeHand {
                if let prev = lastSingleHandPos {
                    let dp = hand.position - prev
                    let localDp = worldToSsiLocal.act(dp)
                    let scale = Float(max(metersPerWorldMeter, 1.0))
                    if isVrPlanning || simd_length(hand.pinchStartPos - ssiCenterWorld) <= (ssiRadiusM + 0.18) {
                        events.append(.panGeo(deltaEastM: -localDp.x * scale, deltaNorthM: localDp.z * scale))
                    }
                }
                lastSingleHandPos = hand.position
            } else {
                lastSingleHandPos = nil
            }

            // Detect quick pinch-tap releases.
            if wasLeftPinch && !left.isPinching {
                if let ev = classifyTap(
                    hand: left,
                    nowTime: nowTime,
                    ssiCenterWorld: ssiCenterWorld,
                    ssiRadiusM: ssiRadiusM,
                    isVrPlanning: isVrPlanning,
                    headPositionWorld: headPositionWorld,
                    headForwardWorld: headForwardWorld
                ) {
                    events.append(ev)
                }
            }
            if wasRightPinch && !right.isPinching {
                if let ev = classifyTap(
                    hand: right,
                    nowTime: nowTime,
                    ssiCenterWorld: ssiCenterWorld,
                    ssiRadiusM: ssiRadiusM,
                    isVrPlanning: isVrPlanning,
                    headPositionWorld: headPositionWorld,
                    headForwardWorld: headForwardWorld
                ) {
                    events.append(ev)
                }
            }

            let hadRelease = (wasLeftPinch && !left.isPinching) || (wasRightPinch && !right.isPinching)
            return (events, anyPinching || hadRelease)
        }
    }

    private func updateHand(_ state: inout HandPinchState, anchor: HandAnchor?, nowTime: CFTimeInterval) {
        guard let anchor, anchor.isTracked, let skeleton = anchor.handSkeleton else {
            state.tracked = false
            state.isPinching = false
            return
        }
        state.tracked = true
        let thumbTip = skeleton.joint(.thumbTip)
        let indexTip = skeleton.joint(.indexFingerTip)
        guard thumbTip.isTracked && indexTip.isTracked else {
            state.isPinching = false
            return
        }
        let thumbWorld = anchor.originFromAnchorTransform * thumbTip.anchorFromJointTransform
        let indexWorld = anchor.originFromAnchorTransform * indexTip.anchorFromJointTransform
        let pThumb = SIMD3<Float>(thumbWorld.columns.3.x, thumbWorld.columns.3.y, thumbWorld.columns.3.z)
        let pIndex = SIMD3<Float>(indexWorld.columns.3.x, indexWorld.columns.3.y, indexWorld.columns.3.z)
        let pinchPos = (pThumb + pIndex) * 0.5
        let gap = simd_length(pThumb - pIndex)
        state.position = pinchPos

        if !state.isPinching && gap <= Self.pinchEngageMeters {
            state.isPinching = true
            state.pinchStartPos = pinchPos
            state.pinchStartTime = nowTime
            state.maxDisplacement = 0
        } else if state.isPinching {
            state.maxDisplacement = max(state.maxDisplacement, simd_length(pinchPos - state.pinchStartPos))
            if gap >= Self.pinchReleaseMeters {
                state.isPinching = false
            }
        }
    }

    private func classifyTap(
        hand: HandPinchState,
        nowTime: CFTimeInterval,
        ssiCenterWorld: SIMD3<Float>,
        ssiRadiusM: Float,
        isVrPlanning: Bool,
        headPositionWorld: SIMD3<Float>,
        headForwardWorld: SIMD3<Float>
    ) -> XrHandGestureEvent? {
        guard (nowTime - hand.pinchStartTime) <= Self.tapMaxDurationSec,
              hand.maxDisplacement <= Self.tapMaxDisplacementMeters
        else {
            return nil
        }
        let distToCenter = simd_length(hand.position - ssiCenterWorld)
        if !isVrPlanning && abs(distToCenter - ssiRadiusM) <= Self.rimToggleMarginMeters {
            return .toggleVrPlanning
        }
        let rawDir = hand.position - headPositionWorld
        let len = simd_length(rawDir)
        let dir = (len > 1e-4) ? (rawDir / len) : headForwardWorld
        return .tapWorld(originWorld: headPositionWorld, directionWorld: dir)
    }
}
