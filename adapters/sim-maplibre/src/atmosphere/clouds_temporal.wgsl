// Temporal reprojection with neighbourhood clamping and disocclusion rejection for volumetric clouds.

@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var clouds_raw: texture_2d<f32>;
@group(0) @binding(2) var clouds_prev: texture_2d<f32>;
@group(0) @binding(3) var cloud_depth_flash: texture_2d<f32>;
@group(0) @binding(4) var scene_depth_tex: texture_2d<f32>;
@group(0) @binding(5) var clamp_sampler: sampler;

struct FullscreenOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> FullscreenOut {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    var out: FullscreenOut;
    out.clip = vec4<f32>(uv * 2.0 - vec2<f32>(1.0), 0.0, 1.0);
    out.uv = vec2<f32>(uv.x, 1.0 - uv.y);
    return out;
}

fn world_from_uv_depth(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = u_atmo.inv_clip_from_anchor_enu * vec4<f32>(ndc, depth, 1.0);
    return h.xyz / max(abs(h.w), 1e-6) * sign(h.w);
}

// Objects further off than this no longer cut a column of cloud noticeably short.
const NEAR_OBJECT_M: f32 = 2000.0;

fn near_object(px: vec2<f32>, size: vec2<f32>) -> f32 {
    let at = clamp(floor(px), vec2<f32>(0.0), size - 1.0);
    let depth = textureLoad(scene_depth_tex, vec2<i32>(at), 0).r;
    if (depth <= 0.0) { return NEAR_OBJECT_M; }
    return min(NEAR_OBJECT_M, length(world_from_uv_depth((at + 0.5) / size, depth)));
}

// Whether history between `nearest` and `farthest` metres deep came from the other side of
// an outline than a ray that ends `here`.
fn outline_crossed(here: f32, nearest: f32, farthest: f32) -> bool {
    return nearest < 0.5 * here || farthest > 2.0 * here;
}

// Inside cloud, a ray that ends on the aircraft holds only the few metres of
// mist in front of it. Used for the open sky beside it, that history leaves pale
// copies of the tail behind the aircraft, and the sky's history veils its nose.
// The aircraft hardly moves across the picture from one frame to the next, so its
// outline now also tells which side the history came from. It still wanders by a
// texel or two, so look a little wider once the picture is moving.
fn across_outline(uv: vec2<f32>, prev_uv: vec2<f32>, cloud_res: vec2<f32>) -> bool {
    let size = vec2<f32>(textureDimensions(scene_depth_tex));
    let moved = length((prev_uv - uv) * cloud_res);
    let reach = (0.5 + 2.5 * smoothstep(1.0, 8.0, moved)) * size / cloud_res;
    let here = near_object(uv * size, size);
    let there = prev_uv * size;
    let taps = vec4<f32>(near_object(there - reach, size), near_object(there + reach, size),
        near_object(there + vec2<f32>(reach.x, -reach.y), size),
        near_object(there + vec2<f32>(-reach.x, reach.y), size));
    let middle = near_object(there, size);
    let nearest = min(middle, min(min(taps.x, taps.y), min(taps.z, taps.w)));
    let farthest = max(middle, max(max(taps.x, taps.y), max(taps.z, taps.w)));
    return outline_crossed(here, nearest, farthest);
}

// Advection is in true east/north, matching the deck sampling transform.
// For an eyewall, follow the rotating field instead of the surface wind.
fn cloud_motion(p: vec3<f32>) -> vec2<f32> {
    let eye = u_atmo.field.cyclone;
    let offset = p.xy - eye.xy;
    let storm = u_atmo.field.vortex;
    if (storm.x > 0.0 && length(offset) < eye.w) {
        let x = length(offset) / eye.z;
        let spin = storm.z * u_atmo.field.cyclone_flow.w / (eye.z * max(1.0, x * x));
        return u_atmo.field.cyclone_flow.xy + vec2<f32>(-offset.y, offset.x) * spin;
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        if (distance(p.xy, cell.position.xy) < 1.5 * cell.radii.y) {
            return cell.flow.zw;
        }
    }
    let theta = u_atmo.wind_and_post.y;
    let ice = u_atmo.observer_and_time.x + p.z >= u_atmo.field.state.z;
    let speed = u_atmo.wind_and_post.x * select(1.0, 2.1, ice);
    return -vec2<f32>(sin(theta), cos(theta)) * speed;
}

// Reflect offsets at the image boundary to preserve the primary parity.
fn neighbour(p: vec2<i32>, last: vec2<i32>) -> vec2<i32> {
    let q = min(abs(p), 2 * last - p);
    return vec2<i32>(q.x / 2, q.y);
}

struct Neighbourhood {
    color: vec4<f32>,
    mean: vec4<f32>,
    low: vec4<f32>,
    high: vec4<f32>,
    depth_km: f32,
    missing: bool,
};

// Reconstruct parallax with the same opacity and phase weights as
// the light. Clear rays have no disparity. Keep the raymarcher's 80 m
// near limit even when a half-float depth rounds down.
fn neighbourhood_depth(km: vec4<f32>, opacity: vec4<f32>, center_km: f32,
                       center_opacity: f32, primary: bool) -> f32 {
    let taps = select(vec4<f32>(0.25), vec4<f32>(0.125, 0.125, 0.25, 0.25), primary);
    let weights = taps * opacity;
    let central = select(0.0, 0.25 * center_opacity, primary);
    let total = dot(weights, vec4<f32>(1.0)) + central;
    let disparity = dot(weights, 1.0 / max(km, vec4<f32>(0.08))) + central / max(center_km, 0.08);
    return total / max(disparity, 1e-9);
}

// Once cloud hides the entire edge, a complementary ray along the
// terrain silhouette must resolve like the rest of the cloudy sky.
fn edge_visibility(trans: vec4<f32>, center: f32) -> f32 {
    let outer = max(max(trans.x, trans.y), max(trans.z, trans.w));
    return cloud_edge_weight(max(center, outer));
}

fn gather(px: vec2<i32>, last: vec2<i32>) -> Neighbourhood {
    if (u_atmo.field.sampling.w == 0u) {
        let color = textureLoad(clouds_raw, px, 0);
        var mean = vec4<f32>(0.0);
        var low = color;
        var high = color;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let pos = clamp(px + vec2<i32>(x, y), vec2<i32>(0), last);
                let tap = textureLoad(clouds_raw, pos, 0);
                mean += tap;
                low = min(low, tap);
                high = max(high, tap);
            }
        }
        return Neighbourhood(color, mean / 9.0, low, high, textureLoad(cloud_depth_flash, px, 0).r, false);
    }

    // Diagonals surround a primary sample. The four axial neighbours
    // surround a complementary one. All four always contain traced rays.
    let row = cloud_row(px.y);
    let extra = (px.x & 1) != row.parity;
    let coord = vec2<i32>(packed_column(px.x, row), px.y);
    let center = textureLoad(clouds_raw, coord, 0);
    let k = select(1, 0, extra);
    let a = neighbour(px + vec2<i32>(-1, -k), last);
    let b = neighbour(px + vec2<i32>(1, k), last);
    let c = neighbour(px + vec2<i32>(k, -1), last);
    let d = neighbour(px + vec2<i32>(-k, 1), last);
    let ca = textureLoad(clouds_raw, a, 0);
    let cb = textureLoad(clouds_raw, b, 0);
    let cc = textureLoad(clouds_raw, c, 0);
    let cd = textureLoad(clouds_raw, d, 0);
    // For a primary pixel both a and b lie half a step away in phase.
    // Together they get the same weight as c or d at ±1/4. The four
    // axial neighbours of a complementary pixel already span all quarters.
    let diagonal = (ca + cb + 2.0 * (cc + cd)) / 6.0;
    let mean = select(diagonal, (ca + cb + cc + cd) * 0.25, extra);
    let trans = vec4<f32>(ca.a, cb.a, cc.a, cd.a);
    let edge = select(1.0, edge_visibility(trans, center.a), extra);
    let missing = center.a < 0.0 || edge == 0.0;
    let color = select(mix(mean, center, edge), mean, missing);
    let low = min(color, min(min(ca, cb), min(cc, cd)));
    let high = max(color, max(max(ca, cb), max(cc, cd)));
    let direct = textureLoad(cloud_depth_flash, coord, 0).r;
    if (!missing && (direct < 0.0 || (extra && edge == 1.0))) {
        return Neighbourhood(color, mean, low, high, direct, false);
    }
    let km = vec4<f32>(textureLoad(cloud_depth_flash, a, 0).r, textureLoad(cloud_depth_flash, b, 0).r,
                       textureLoad(cloud_depth_flash, c, 0).r, textureLoad(cloud_depth_flash, d, 0).r);
    let local = neighbourhood_depth(km, 1.0 - trans, direct, 1.0 - center.a, !extra);
    let depth = select(local, mix(local, direct, edge), extra && !missing);
    let blocked = all(km < vec4<f32>(0.0)) && missing;
    return Neighbourhood(color, mean, low, high, select(depth, -1.0, blocked), missing);
}

// At the focus of expansion the screen velocity is zero even when the
// eye is flying through a fog bank. Subtract the rotated ray's clip
// depth to recover the advance relative to the cloud itself.
fn column_advance(prev_w: f32, ray_w: f32, range: f32) -> f32 {
    return abs(prev_w - ray_w * range) / max(1.0, range);
}

fn column_overlap(travel: f32) -> f32 {
    // An appreciable part of the previous column has passed behind
    // the eye. Its radiance can no longer describe this line of sight.
    return 1.0 - smoothstep(0.08, 0.55, travel);
}

// Once a nearby wisp clears, the newly visible, distant cloud has
// almost no parallax. Using its screen velocity alone can preserve
// the wisp for hundreds of metres. For constant travel d and history
// weight w, the mean age in metres is d*w/(1-w). Target 32 m and
// retain enough samples at high speed to average the ray jitter.
fn translation_limit(displacement_m: f32) -> f32 {
    let trail_m = 32.0;
    return max(0.84, trail_m / (trail_m + displacement_m));
}

// Revealing clear sky can send the estimated cloud range to infinity
// even as a nearby wisp passes the camera. Screen velocity alone would
// pin that wisp to the sky. Scale parallax back to a displacement,
// leaving pure rotation and opaque clouds alone.
fn clear_air_history(displacement: f32, transmittance: f32) -> f32 {
    let retreat = smoothstep(0.25, 4.0, displacement) * smoothstep(0.72, 0.97, transmittance);
    return 1.0 - 0.83 * retreat;
}

// Repeated bilinear history taps soften a moving edge. Factor the
// central Catmull-Rom weights into a single bilinear tap and omit the
// four low-weight corners, renormalizing to preserve constant radiance.
fn history_sample(uv: vec2<f32>, size: vec2<f32>, motion: f32) -> vec4<f32> {
    let linear = textureSampleLevel(clouds_prev, clamp_sampler, uv, 0.0);
    if (motion < 0.015 || linear.a > 1.0) { return linear; }
    let pos = uv * size;
    let center = floor(pos - vec2<f32>(0.5)) + vec2<f32>(0.5);
    let f = pos - center;
    let curve = 0.5 * f * (1.0 - f);
    let left = -curve * (1.0 - f);
    let right = -curve * f;
    let middle = 1.0 + curve;
    let blend = (f + curve * (3.0 * f - 1.0)) / middle;
    let sample_uv = (center + blend) / size;
    let low = (center - 1.0) / size;
    let high = (center + 2.0) / size;
    let mid = textureSampleLevel(clouds_prev, clamp_sampler, sample_uv, 0.0);
    let l = textureSampleLevel(clouds_prev, clamp_sampler, vec2<f32>(low.x, sample_uv.y), 0.0);
    let r = textureSampleLevel(clouds_prev, clamp_sampler, vec2<f32>(high.x, sample_uv.y), 0.0);
    let u = textureSampleLevel(clouds_prev, clamp_sampler, vec2<f32>(sample_uv.x, low.y), 0.0);
    let d = textureSampleLevel(clouds_prev, clamp_sampler, vec2<f32>(sample_uv.x, high.y), 0.0);
    if (mid.a > 1.0 || any(vec4<f32>(l.a, r.a, u.a, d.a) > vec4<f32>(1.0))) { return linear; }
    let result = mid * (middle.x * middle.y) + (l * left.x + r * right.x) * middle.y
        + (u * left.y + d * right.y) * middle.x;
    let norm = 1.0 - curve.x * curve.y;
    let low_tap = min(mid, min(min(l, r), min(u, d)));
    let high_tap = max(mid, max(max(l, r), max(u, d)));
    let cubic = clamp(result / norm, low_tap, high_tap);
    return mix(linear, cubic, 0.88 * smoothstep(0.015, 0.5, motion));
}

// Neighbour averaging removes both phase noise and real gradients. Estimate
// the shared gradient from the last resolved frame, never a single new ray.
// The diagonal offsets are one cloud texel away, measured radially.
fn history_detail(history: vec4<f32>, uv: vec2<f32>, res: vec2<f32>) -> vec4<f32> {
    let px = vec2<f32>(0.70710678) / res;
    let diagonal = vec2<f32>(px.x, -px.y);
    let a = textureSampleLevel(clouds_prev, clamp_sampler, uv + px, 0.0);
    let b = textureSampleLevel(clouds_prev, clamp_sampler, uv - px, 0.0);
    let c = textureSampleLevel(clouds_prev, clamp_sampler, uv + diagonal, 0.0);
    let d = textureSampleLevel(clouds_prev, clamp_sampler, uv - diagonal, 0.0);
    if (any(vec4<f32>(a.a, b.a, c.a, d.a) > vec4<f32>(1.0))) { return vec4<f32>(0.0); }
    return history - (a + b + c + d) * 0.25;
}

// Stop at the first channel to leave the current neighbourhood. Retain
// the same scale for premultiplied light and transmittance at the rim.
fn restore_detail(color: vec4<f32>, delta: vec4<f32>, low: vec4<f32>, high: vec4<f32>) -> vec4<f32> {
    let room = select(color - low, high - color, delta > vec4<f32>(0.0));
    let change = abs(delta);
    let limit = select(vec4<f32>(1.0), room / max(change, vec4<f32>(1e-7)), change > room);
    let weight = min(min(limit.x, limit.y), min(limit.z, limit.w));
    return color + max(0.0, weight) * delta;
}

// Metal can truncate writes to RGBA16Float. Repeating that conversion
// on small updates gradually darkens a stationary cloud. Round the 23
// fraction bits to 10, ties to even, without optional f16 operations.
// A bias of 2^-14 gives positive subnormals the same spacing as the
// smallest normal half. Colour and transmittance are non-negative.
fn round_history(value: vec4<f32>) -> vec4<f32> {
    let least = vec4<f32>(1.0 / 16384.0);
    let bias = select(vec4<f32>(0.0), least, value < least);
    let bits = bitcast<vec4<u32>>(value + bias);
    let low = (bits >> vec4<u32>(13u)) & vec4<u32>(1u);
    let rounded = (bits + vec4<u32>(4095u) + low) & vec4<u32>(0xffffe000u);
    return bitcast<vec4<f32>>(rounded) - bias;
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.clip.xy);
    let cloud_res = textureDimensions(clouds_raw);
    let local = gather(px, vec2<i32>(cloud_res) - 1);
    let curr = local.color;
    let contrast = smoothstep(0.08, 0.78, local.high.a - local.low.a);
    // The primary's own phase supplies the final quarter. Keep direct
    // samples at depth discontinuities sharper to preserve silhouettes.
    let primary = u_atmo.field.sampling.w != 0u && (px.x & 1) == cloud_row(px.y).parity;
    let fresh = mix(curr, local.mean, select(0.48 + 0.25 * contrast, 0.75, primary));
    let dist = 1000.0 * local.depth_km;
    // Tag foreground holes even on the first frame. A clear sky value here
    // would leave dark copies of a moving wing behind it. The out-of-range
    // transmittance survives bilinear taps with >1/16 occluder coverage.
    if (dist < 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 16.0); }
    if (u_atmo.field.sampling.z == 0u) { return fresh; }
    // A jittered step may miss a fine cloud on alternate frames. Keep
    // accumulating its neighbours during slow motion instead of flickering.
    let range = select(dist, 18000.0, dist <= 1.0 || fresh.a > 0.9999);
    // Beyond a few optical depths in rain the new sample is almost
    // entirely airlight. Accumulating older, darker light leaves a band
    // at the horizon during a descent through cloud base.
    let fog = smoothstep(0.00032, MIST_EXTINCTION, fog_at_eye());
    let obscured = fog * smoothstep(1.3, 4.2, cloud_haze(mist_weight()) * range);
    if (obscured >= 1.0) { return fresh; }
    let rd = normalize(world_from_uv_depth(in.uv, 1.0));
    let pos = rd * range;
    let velocity = cloud_motion(pos);
    let p_reproj = pos - vec3<f32>(velocity * u_atmo.field.state.x, 0.0);
    let prev_clip = u_atmo.prev_clip_from_curr_enu * vec4<f32>(p_reproj, 1.0);
    if (prev_clip.w <= 0.1) {
        return fresh;
    }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let prev_uv = vec2<f32>(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
    if (any(prev_uv < vec2<f32>(0.0)) || any(prev_uv > vec2<f32>(1.0))) {
        return fresh;
    }

    if (across_outline(in.uv, prev_uv, vec2<f32>(cloud_res))) {
        return fresh;
    }

    // Project the direction at infinity (w = 0) to remove the part of
    // screen motion caused solely by the camera turning.
    let res = vec2<f32>(cloud_res);
    let prev_ray = u_atmo.prev_clip_from_curr_enu * vec4<f32>(rd, 0.0);
    let parallax = 0.5 * length((prev_ndc - prev_ray.xy / max(1e-4, prev_ray.w)) * res);
    let travel = column_advance(prev_clip.w, prev_ray.w, range);
    let forward_px = travel * res.y;
    let motion_px = length((prev_uv - in.uv) * res);
    let turn = smoothstep(0.2, 9.0, motion_px);
    let travel_px = max(parallax, forward_px);
    let displacement = travel_px * range / res.y;
    let shift = smoothstep(0.3, 8.0, travel_px);
    let motion = max(shift, turn);

    // Stochastic coverage at a thin cloud edge can change even when the
    // same volume remains in view. Reject history only when the neighbourhood
    // no longer supports it. Rotation alone does not invalidate cloud depth.
    let history = history_sample(prev_uv, res, motion_px);
    if (history.a > 1.0) { return fresh; }
    let extent = local.high - local.low;
    let pad = extent * 0.46 + vec4<f32>(mix(0.042, 0.012, shift));
    let bounded = clamp(history, max(local.low - pad, vec4<f32>(0.0)), local.high + pad);
    // Clip along the segment joining the two estimates. Independently
    // clamping RGB and transmittance introduces bright or dark fringes.
    let excess = abs(history - bounded) / max(abs(history - fresh), vec4<f32>(1e-5));
    let clip = max(max(excess.r, excess.g), max(excess.b, excess.a));
    // Give direct rays more weight than interpolated checkerboard holes.
    let staggered = select(0.988, 0.996, local.missing);
    let stable = select(0.987, staggered, u_atmo.field.sampling.w != 0u);
    let near = (1.0 - smoothstep(80.0, 480.0, dist)) * (1.0 - curr.a);
    let aligned = mix(stable, 0.988, turn);
    let moving = mix(aligned, 0.86, smoothstep(0.3, 3.5, travel_px));
    let trust = min(translation_limit(displacement), mix(moving, 0.69 + 0.08 * near, shift));
    // Average the first few frames after a cut. High steady-state weights
    // applied immediately would freeze the very first noisy frame.
    let age = f32(u_atmo.field.sampling.z);
    let blend = min(trust, age / (age + 1.0)) * (1.0 - clip * mix(0.074, 0.8, shift));
    // During a descent the previous frustum can cut across the middle
    // of a nearby cloud. Fade over part of the displacement so the edge
    // cannot leave a curved seam. A pure pan loses only the filter
    // footprint at the previous border. The column stays in view.
    let margin = min(prev_uv, vec2<f32>(1.0) - prev_uv);
    let turn_loss = min(1.0 / res, 0.65 * abs(prev_uv - in.uv));
    let rolloff = clamp(mix(turn_loss, 0.65 * abs(prev_uv - in.uv), shift),
        vec2<f32>(1e-6), vec2<f32>(0.085));
    let support = smoothstep(vec2<f32>(0.0), rolloff, margin);
    let overlap = column_overlap(travel);
    let confidence = min(support.x, support.y) * (1.0 - obscured) * overlap;
    let current = mix(curr, fresh, mix(0.85, 1.0, motion));
    let retained = clear_air_history(displacement, fresh.a);
    let reuse = blend * confidence * retained;
    // Discount the correction on turns. Missing support and rejection
    // of stale history must suppress it along with the old radiance.
    let detail = mix(0.55, 0.066, turn) * reuse * history_detail(history, prev_uv, res);
    let corrected = restore_detail(current, detail, local.low, local.high);
    return round_history(mix(corrected, history, reuse));
}
