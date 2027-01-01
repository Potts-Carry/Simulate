import Foundation
import simd

/// Raycasts in the room against the floating 3D SSI globe.
public enum XrSsiMath {
    /// Default locked physical diameter (`0.35 m`, radius `0.175 m`) of the floating SSI sphere.
    public static let defaultSsiRadiusM: Float = 0.175

    /// Intersects a ray (`rayOrigin + t * rayDir`, `t >= 0`) with the floating SSI sphere.
    ///
    /// Returns the nearest forward hit distance `t` in metres, or `nil` on miss / invalid input.
    public static func rayIntersectSsiSphere(
        rayOrigin: SIMD3<Float>,
        rayDir: SIMD3<Float>,
        center: SIMD3<Float>,
        radius: Float = defaultSsiRadiusM
    ) -> Float? {
        guard radius.isFinite, radius > 0.0 else { return nil }
        let dirLen = simd_length(rayDir)
        guard dirLen.isFinite, dirLen > 1e-6 else { return nil }
        let d = rayDir / dirLen
        let oc = rayOrigin - center
        let b = simd_dot(oc, d)
        let c = simd_dot(oc, oc) - radius * radius
        let disc = b * b - c
        guard disc >= 0.0 else { return nil }
        let sqrtDisc = sqrt(disc)
        let tNear = -b - sqrtDisc
        if tNear >= 0.0 {
            return tNear
        }
        let tFar = -b + sqrtDisc
        return tFar >= 0.0 ? tFar : nil
    }
}
