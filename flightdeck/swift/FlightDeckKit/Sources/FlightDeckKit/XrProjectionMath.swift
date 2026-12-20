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

    /// Computes the screen-space rotation (`radians`, clamped to `±maxAbsRad`, default `±25°`)
    /// needed so floating traffic tags stay level with the Earth horizon under head roll.
    public static func headHorizonRollRad(
        enuToWorld: simd_float3x3,
        headInv3x3: simd_float3x3,
        maxAbsRad: Float = 25.0 * .pi / 180.0
    ) -> Float {
        let upWorld = enuToWorld * SIMD3<Float>(0.0, 0.0, 1.0)
        let upHead = headInv3x3 * upWorld
        let xyLen = hypotf(upHead.x, upHead.y)
        guard xyLen.isFinite, xyLen > 0.2 else { return 0.0 }
        let rawRoll = atan2f(-upHead.x, upHead.y)
        guard rawRoll.isFinite else { return 0.0 }
        let limit = max(maxAbsRad, 0.0)
        return min(max(rawRoll, -limit), limit)
    }
}

/// Pure screen-space layout math for optical-clear-zone traffic reticles, non-colliding
/// 2-line tags, and 360° off-axis chevron annotations (NDC pixel space: `+X` right, `+Y` up).
public enum XrTrafficLabelLayout {
    /// Placement output for an in-FOV 2-line traffic data block and its rim leader tick.
    public struct InFovTagPlacement: Equatable, Sendable {
        /// Left-horizontal, vertical-center origin of line 1 in NDC pixels.
        public var line1OriginPx: SIMD2<Float>
        /// Bounding box `[minX, minY, maxX, maxY]` enclosing both lines in NDC pixels.
        public var boxPx: SIMD4<Float>
        /// Leader line start point on the outer rim of the optical clear aperture.
        public var leaderStartPx: SIMD2<Float>
        /// Leader line end point at the nearest corner of `boxPx`.
        public var leaderEndPx: SIMD2<Float>
        /// Chosen quadrant (`0` upper-right, `1` upper-left, `2` lower-right, `3` lower-left).
        public var quadrant: Int
    }

    /// Computes a standoff quadrant for a 2-line traffic data block that stays strictly outside
    /// the optical clear aperture and avoids the projected screen-space velocity vector.
    public static func inFovTagPlacement(
        centerPx: SIMD2<Float>,
        clearRadiusPx: Float,
        velDirScreen: SIMD2<Float>?,
        line1WidthPx: Float,
        line2WidthPx: Float,
        lineHeightPx: Float,
        lineSpacingPx: Float
    ) -> InFovTagPlacement {
        let boxW = max(line1WidthPx, line2WidthPx, 1.0)
        let boxH = max(lineHeightPx * 2.0 + lineSpacingPx, 1.0)
        let gapX = clearRadiusPx + 18.0
        let gapY = clearRadiusPx + 10.0

        struct Candidate {
            let quadrant: Int
            let box: SIMD4<Float>
            let dir: SIMD2<Float>
            let leaderEnd: SIMD2<Float>
        }

        let candidates: [Candidate] = [
            Candidate(
                quadrant: 0,
                box: SIMD4(centerPx.x + gapX, centerPx.y + gapY, centerPx.x + gapX + boxW, centerPx.y + gapY + boxH),
                dir: simd_normalize(SIMD2<Float>(1.0, 0.65)),
                leaderEnd: SIMD2(centerPx.x + gapX - 2.0, centerPx.y + gapY + 2.0)
            ),
            Candidate(
                quadrant: 1,
                box: SIMD4(centerPx.x - gapX - boxW, centerPx.y + gapY, centerPx.x - gapX, centerPx.y + gapY + boxH),
                dir: simd_normalize(SIMD2<Float>(-1.0, 0.65)),
                leaderEnd: SIMD2(centerPx.x - gapX + 2.0, centerPx.y + gapY + 2.0)
            ),
            Candidate(
                quadrant: 2,
                box: SIMD4(centerPx.x + gapX, centerPx.y - gapY - boxH, centerPx.x + gapX + boxW, centerPx.y - gapY),
                dir: simd_normalize(SIMD2<Float>(1.0, -0.65)),
                leaderEnd: SIMD2(centerPx.x + gapX - 2.0, centerPx.y - gapY - 2.0)
            ),
            Candidate(
                quadrant: 3,
                box: SIMD4(centerPx.x - gapX - boxW, centerPx.y - gapY - boxH, centerPx.x - gapX, centerPx.y - gapY),
                dir: simd_normalize(SIMD2<Float>(-1.0, -0.65)),
                leaderEnd: SIMD2(centerPx.x - gapX + 2.0, centerPx.y - gapY - 2.0)
            ),
        ]

        let chosen: Candidate
        if let v = velDirScreen, simd_length_squared(v) > 1e-4 {
            let vn = simd_normalize(v)
            let urClear = simd_dot(candidates[0].dir, vn) < 0.35
                && !(vn.x > 0.15 && vn.y > -0.25)
            if urClear {
                chosen = candidates[0]
            } else {
                chosen = candidates.min(by: { simd_dot($0.dir, vn) < simd_dot($1.dir, vn) }) ?? candidates[1]
            }
        } else {
            chosen = candidates[0]
        }

        let rimDir = simd_normalize(chosen.leaderEnd - centerPx)
        let leaderStart = centerPx + rimDir * (clearRadiusPx + 2.0)
        // Line 1 is drawn vertically centered at `line1OriginPx.y`, spanning `[y - h/2, y + h/2]`.
        let line1Origin = SIMD2<Float>(chosen.box.x, chosen.box.w - lineHeightPx * 0.5)
        return InFovTagPlacement(
            line1OriginPx: line1Origin,
            boxPx: chosen.box,
            leaderStartPx: leaderStart,
            leaderEndPx: chosen.leaderEnd,
            quadrant: chosen.quadrant
        )
    }

    /// Placement output for an AC 25-11B / DO-317B / DOT/FAA/AM-25/07 off-FOV peripheral cue.
    public struct OffAxisCuePlacement: Equatable, Sendable {
        /// Chevron tip location in NDC space (`[-1, 1]`).
        public var tipNdc: SIMD2<Float>
        /// Unit direction vector in screen space pointing toward the target.
        public var dir: SIMD2<Float>
        /// True when anchored near the horizon on the left/right screen border.
        public var isHorizonEdge: Bool
        /// Unsigned off-boresight azimuth angle in whole degrees (`0...180`).
        public var offBoresightDeg: Int
    }

    /// Computes a compact off-FOV cue placement:
    /// - Targets within `±35°` of the horizon (or behind the pilot) clamp cleanly to the
    ///   left/right screen border near the horizon line so rear traffic never flips vertically.
    /// - Steeply elevated/depressed `TA`/`RA` alerts fall back to the polar outer ring.
    public static func offAxisHorizonCaretPlacement(
        worldDir: SIMD3<Float>,
        headInv3x3: simd_float3x3,
        ringNdcRadius: Float,
        horizonElevationThresholdRad: Float = 35.0 * .pi / 180.0
    ) -> OffAxisCuePlacement {
        let len = simd_length(worldDir)
        let wd = (len.isFinite && len > 1e-6) ? (worldDir / len) : SIMD3<Float>(1.0, 0.0, 0.0)
        let dHead = headInv3x3 * wd
        // Head space: +X right, +Y up, -Z forward.
        let forward = -dHead.z
        let azRad = atan2f(dHead.x, forward)
        let offBoresightDeg = min(max(Int((abs(azRad) * 180.0 / .pi).rounded()), 0), 180)
        let horizLen = max(hypotf(dHead.x, forward), 1e-5)
        let elRad = atan2f(dHead.y, horizLen)
        let r = min(max(ringNdcRadius, 0.50), 0.88)

        if abs(elRad) <= horizonElevationThresholdRad || forward < 0.0 {
            let sideSign: Float = dHead.x >= 0.0 ? 1.0 : -1.0
            let yClamped = min(max(elRad / horizonElevationThresholdRad * 0.22, -0.22), 0.22)
            return OffAxisCuePlacement(
                tipNdc: SIMD2<Float>(sideSign * r, yClamped),
                dir: SIMD2<Float>(sideSign, 0.0),
                isHorizonEdge: true,
                offBoresightDeg: offBoresightDeg
            )
        }
        let angleRad = XrProjectionMath.offAxisHeadAngleRad(worldDir: wd, headInv3x3: headInv3x3)
        let dir = SIMD2<Float>(cosf(angleRad), sinf(angleRad))
        return OffAxisCuePlacement(
            tipNdc: dir * r,
            dir: dir,
            isHorizonEdge: false,
            offBoresightDeg: offBoresightDeg
        )
    }

    /// Computes the left-horizontal, vertical-center glyph origin for an off-axis chevron tag
    /// inward from the chevron along `-dir` so the tag never overlaps the chevron at any angle.
    public static func offAxisChevronTagOriginPx(
        tipPx: SIMD2<Float>,
        dir: SIMD2<Float>,
        chevronLenPx: Float,
        tagWidthPx: Float,
        tagHeightPx: Float
    ) -> SIMD2<Float> {
        let len = simd_length(dir)
        let d = (len.isFinite && len > 1e-5) ? (dir / len) : SIMD2<Float>(1.0, 0.0)
        let halfExtentAlongDir = 0.5 * abs(d.x) * tagWidthPx + 0.5 * abs(d.y) * tagHeightPx
        let centerPx = tipPx - d * (chevronLenPx + 12.0 + halfExtentAlongDir)
        return SIMD2<Float>(centerPx.x - 0.5 * tagWidthPx, centerPx.y)
    }
}
