import Foundation
import simd

/// Guards conformal 3D XR overlays against ARKit tracking loss or anomalous single-frame pose jumps
/// (for example, moving inside an aircraft cabin without visionOS Travel Mode enabled).
public struct XrTrackingGuard: Equatable, Sendable {
    /// Default alert shown whenever tracking is lost or jumps beyond plausible single-frame limits.
    public static let degradedAlertMessage = "TRACKING LOST — ENABLE TRAVEL MODE & ALIGN CABIN"

    /// Maximum plausible single-frame head translation (`metres`) before tripping the jump guard.
    public let maxTranslationJumpMeters: Float
    /// Maximum plausible single-frame head rotation (`radians`) before tripping the jump guard.
    public let maxRotationJumpRadians: Float
    /// Consecutive stable tracked frames required to clear a degraded alert automatically.
    public let recoveryStableFramesRequired: Int

    /// Whether tracking is currently considered degraded (conformal outside layers should be hidden).
    public private(set) var isTrackingDegraded: Bool = false
    /// Human-readable alert message while ``isTrackingDegraded`` is `true`, or `nil` when healthy.
    public private(set) var statusReason: String?
    /// Consecutive stable tracked frames observed since the most recent tracking fault.
    public private(set) var stableFramesCount: Int = 0
    /// Most recent finite head transform (`originFromHead`) observed by the guard.
    public private(set) var lastTransform: simd_float4x4?

    /// Creates a tracking guard with configurable jump thresholds and auto-recovery frame count.
    public init(
        maxTranslationJumpMeters: Float = 1.5,
        maxRotationJumpDegrees: Float = 35.0,
        recoveryStableFramesRequired: Int = 12
    ) {
        self.maxTranslationJumpMeters = max(maxTranslationJumpMeters, 0.1)
        self.maxRotationJumpRadians = max(maxRotationJumpDegrees, 1.0) * (Float.pi / 180.0)
        self.recoveryStableFramesRequired = max(recoveryStableFramesRequired, 1)
    }

    /// Evaluates one frame's `DeviceAnchor` tracking status and `originFromHead` transform.
    ///
    /// Returns `true` when conformal XR overlays are safe to display (`!isTrackingDegraded`).
    @discardableResult
    public mutating func update(
        isTracked: Bool,
        originFromHead: simd_float4x4?
    ) -> Bool {
        guard isTracked, let transform = originFromHead, Self.isFiniteTransform(transform) else {
            tripDegraded()
            return false
        }

        if let prev = lastTransform {
            let dp = SIMD3<Float>(
                transform.columns.3.x - prev.columns.3.x,
                transform.columns.3.y - prev.columns.3.y,
                transform.columns.3.z - prev.columns.3.z
            )
            let translationJump = simd_length(dp)
            let rotationJump = Self.rotationAngleRadians(from: prev, to: transform)
            if translationJump > maxTranslationJumpMeters || rotationJump > maxRotationJumpRadians {
                lastTransform = transform
                tripDegraded()
                return false
            }
        }

        lastTransform = transform
        if isTrackingDegraded {
            stableFramesCount += 1
            if stableFramesCount >= recoveryStableFramesRequired {
                isTrackingDegraded = false
                statusReason = nil
                stableFramesCount = 0
            }
            return !isTrackingDegraded
        }
        return true
    }

    /// Clears any degraded state and resets the jump baseline (call on `Align Cabin`).
    public mutating func reset(seedTransform: simd_float4x4? = nil) {
        isTrackingDegraded = false
        statusReason = nil
        stableFramesCount = 0
        if let seedTransform, Self.isFiniteTransform(seedTransform) {
            lastTransform = seedTransform
        } else {
            lastTransform = nil
        }
    }

    private mutating func tripDegraded() {
        isTrackingDegraded = true
        statusReason = Self.degradedAlertMessage
        stableFramesCount = 0
    }

    private static func isFiniteTransform(_ m: simd_float4x4) -> Bool {
        for c in [m.columns.0, m.columns.1, m.columns.2, m.columns.3] {
            if !c.x.isFinite || !c.y.isFinite || !c.z.isFinite || !c.w.isFinite {
                return false
            }
        }
        return true
    }

    private static func rotationAngleRadians(from a: simd_float4x4, to b: simd_float4x4) -> Float {
        let qa = safeQuat(from: a)
        let qb = safeQuat(from: b)
        let dot = min(max(abs(simd_dot(qa.vector, qb.vector)), 0.0), 1.0)
        return 2.0 * acos(dot)
    }

    private static func safeQuat(from m: simd_float4x4) -> simd_quatf {
        let c0 = simd_normalize(SIMD3<Float>(m.columns.0.x, m.columns.0.y, m.columns.0.z))
        let c1 = simd_normalize(SIMD3<Float>(m.columns.1.x, m.columns.1.y, m.columns.1.z))
        let c2 = simd_normalize(SIMD3<Float>(m.columns.2.x, m.columns.2.y, m.columns.2.z))
        let q = simd_quatf(simd_float3x3(columns: (c0, c1, c2)))
        let len = simd_length(q.vector)
        return (len.isFinite && len > 1e-6)
            ? simd_quatf(vector: q.vector / len)
            : simd_quatf(ix: 0, iy: 0, iz: 0, r: 1)
    }
}

/// Immutable value snapshot passed from `@MainActor` `FlightDeckController` to the 90 Hz
/// `CompositorServices` render thread without blocking on main-actor isolation.
public struct XrRenderInputSnapshot: Sendable {
    /// Latest decoded ``FlightDeckFrame`` (`nil` before the first frame completes).
    public let frame: FlightDeckFrame?
    /// Full 3-DoF calibrated cockpit boresight quaternion (`qArkitFromCabin`, including optical trim).
    public let cockpitBoresightQuat: simd_quatf
    /// Active optical see-through reference frame mode (`Cabin Windshield` vs. `Gravity Horizon`).
    public let xrReferenceFrameMode: XrReferenceFrameMode
    /// Virtual/reality terrain blend (`0.0` = pure passthrough, `1.0` = max 85% terrain).
    public let crownTurn: Float
    /// Currently designated ADS-B `trackId`, if any.
    public let designatedTrackId: UInt64?
    /// Active XR operating mode (`.liveCockpit` or `.simulator`).
    public let xrOperatingMode: XrOperatingMode
    /// Whether high-latency community Internet ADS-B tracks may overlay conformal XR symbology.
    public let overlayInternetAdsbInXr: Bool
    /// Whether a live telemetry feed (`CockpitFeed`, Panel, GDL-90, or simulator) is connected.
    public let isConnected: Bool
    /// Concise human-readable transport status string for minimal status cues.
    public let transportStatus: String

    /// Creates an immutable XR render-thread snapshot.
    public init(
        frame: FlightDeckFrame?,
        cockpitBoresightQuat: simd_quatf,
        xrReferenceFrameMode: XrReferenceFrameMode,
        crownTurn: Float,
        designatedTrackId: UInt64?,
        xrOperatingMode: XrOperatingMode,
        overlayInternetAdsbInXr: Bool,
        isConnected: Bool,
        transportStatus: String
    ) {
        self.frame = frame
        self.cockpitBoresightQuat = cockpitBoresightQuat
        self.xrReferenceFrameMode = xrReferenceFrameMode
        self.crownTurn = crownTurn
        self.designatedTrackId = designatedTrackId
        self.xrOperatingMode = xrOperatingMode
        self.overlayInternetAdsbInXr = overlayInternetAdsbInXr
        self.isConnected = isConnected
        self.transportStatus = transportStatus
    }
}

/// Lock-protected mailbox holding the latest ``XrRenderInputSnapshot`` for non-blocking 90 Hz reads.
public final class XrRenderSnapshotBox: @unchecked Sendable {
    private let lock = NSLock()
    private var snapshot: XrRenderInputSnapshot?

    /// Creates a snapshot box optionally seeded with an initial snapshot.
    public init(initial: XrRenderInputSnapshot? = nil) {
        self.snapshot = initial
    }

    /// Replaces the stored snapshot atomically under the mailbox lock.
    public func publish(_ next: XrRenderInputSnapshot) {
        lock.withLock { snapshot = next }
    }

    /// Reads the latest snapshot without blocking on `@MainActor`.
    public func load() -> XrRenderInputSnapshot? {
        lock.withLock { snapshot }
    }

    /// Atomically replaces only ``XrRenderInputSnapshot/frame`` while preserving other fields.
    public func updateFrame(_ frame: FlightDeckFrame) {
        lock.withLock {
            guard let prev = snapshot else {
                snapshot = XrRenderInputSnapshot(
                    frame: frame,
                    cockpitBoresightQuat: simd_quatf(ix: 0, iy: 0, iz: 0, r: 1),
                    xrReferenceFrameMode: .cabinWindshield,
                    crownTurn: 0.55,
                    designatedTrackId: nil,
                    xrOperatingMode: .liveCockpit,
                    overlayInternetAdsbInXr: false,
                    isConnected: false,
                    transportStatus: "Ready"
                )
                return
            }
            snapshot = XrRenderInputSnapshot(
                frame: frame,
                cockpitBoresightQuat: prev.cockpitBoresightQuat,
                xrReferenceFrameMode: prev.xrReferenceFrameMode,
                crownTurn: prev.crownTurn,
                designatedTrackId: prev.designatedTrackId,
                xrOperatingMode: prev.xrOperatingMode,
                overlayInternetAdsbInXr: prev.overlayInternetAdsbInXr,
                isConnected: prev.isConnected,
                transportStatus: prev.transportStatus
            )
        }
    }
}
