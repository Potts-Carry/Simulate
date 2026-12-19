import Foundation
import simd

/// Pure projection and head-relative angle math shared by the stereo Metal XR renderers
/// and unit tests (fixing finite far-plane clipping and per-eye off-axis arrow divergence).
public enum XrProjectionMath {
    /// Builds a right-handed infinite reversed-Z projection matrix from per-eye tangent extents
    /// (`left`, `right`, `top`, `bottom` as positive distances on the unit plane, matching
    /// `CompositorServices` `LayerRenderer.Drawable.View.tangents`).
    ///
    /// Convention (`visionOS` / Metal camera space `+X` right, `+Y` up, `-Z` forward):
    /// - Points at `z_eye = -near` map to NDC `z = 1.0`.
    /// - Points at `z_eye = -infinity` map to NDC `z = 0.0` (so `0 <= z <= w` for all `z_eye <= -near`).
    public static func infiniteReversedZProjection(
        tangents: SIMD4<Float>,
        near: Float = 0.1
    ) -> simd_float4x4 {
        let left = tangents.x
        let right = tangents.y
        let top = tangents.z
        let bottom = tangents.w
        let safeNear = max(near, 1e-4)

        let invWidth = 1.0 / max(left + right, 1e-5)
        let invHeight = 1.0 / max(top + bottom, 1e-5)

        let col0 = SIMD4<Float>(2.0 * invWidth, 0.0, 0.0, 0.0)
        let col1 = SIMD4<Float>(0.0, 2.0 * invHeight, 0.0, 0.0)
        let col2 = SIMD4<Float>(
            (right - left) * invWidth,
            (top - bottom) * invHeight,
            0.0,
            -1.0
        )
        let col3 = SIMD4<Float>(0.0, 0.0, safeNear, 0.0)
        return simd_float4x4(columns: (col0, col1, col2, col3))
    }

    /// Computes the polar screen-rim angle (`radians`, `0` = `+X` right, `+π/2` = `+Y` up)
    /// for an off-axis world-space direction relative to the shared **head center** frame
    /// (`headInv3x3 = inverse(upperLeft3x3(originFromHead))`), guaranteeing identical arrow
    /// placement across left and right eyes even when the target is behind the pilot (`forwardDot < 0`).
    public static func offAxisHeadAngleRad(
        worldDir: SIMD3<Float>,
        headInv3x3: simd_float3x3
    ) -> Float {
        let len = simd_length(worldDir)
        guard len.isFinite, len > 1e-6 else { return 0.0 }
        let dHead = headInv3x3 * (worldDir / len)
        var radial = SIMD2<Float>(dHead.x, dHead.y)
        let radialLen = simd_length(radial)
        // When a target is straight behind the head (`x == y == 0, z > 0`), default consistently
        // to the horizontal right edge so both eyes agree instead of flipping unpredictably.
        if !radialLen.isFinite || radialLen < 1e-5 {
            radial = SIMD2<Float>(1.0, 0.0)
        }
        return atan2(radial.y, radial.x)
    }

    /// Returns whether a homogeneous clip-space point satisfies Metal depth bounds (`0 <= z <= w`).
    public static func isWithinMetalDepthBounds(_ clip: SIMD4<Float>) -> Bool {
        guard clip.w.isFinite, clip.z.isFinite, clip.w > 0.0 else { return false }
        let ndcZ = clip.z / clip.w
        return ndcZ >= 0.0 && ndcZ <= 1.0
    }
}
