// Temporal reprojection with neighbourhood clamping and disocclusion rejection for volumetric clouds.

@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var clouds_raw: texture_2d<f32>;
@group(0) @binding(2) var clouds_prev: texture_2d<f32>;
@group(0) @binding(3) var cloud_depth_flash: texture_2d<f32>;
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

struct Moments {
    sum: vec4<f32>,
    square: vec4<f32>,
    weight: f32,
    disparity: f32,
};

// Survives a bilinear footprint with more than 1/16 foreground coverage.
const BLOCKED_CLOUD = vec4<f32>(0.0, 0.0, 0.0, 16.0);

fn add_tap(m: ptr<function, Moments>, color: vec4<f32>, depth_km: f32, w: f32) {
    if (depth_km < 0.0 || color.a < 0.0) { return; }
    (*m).sum += color * w;
    (*m).square += color * color * w;
    (*m).weight += w;
    (*m).disparity += w * (1.0 - color.a) / max(depth_km, 0.08);
}

fn gather_tap(m: ptr<function, Moments>, pos: vec2<i32>, weight: f32) {
    let c = textureLoad(clouds_raw, pos, 0);
    add_tap(m, c, textureLoad(cloud_depth_flash, pos, 0).r, weight);
}

// The two checkerboard kernels have the same second spatial moment.
// Together they form the separable 1:2:1 filter used on full frames.
fn gather(px: vec2<i32>, last: vec2<i32>, center: vec4<f32>, depth: f32, extra: bool) -> Moments {
    var m: Moments;
    if (u_atmo.field.sampling.w == 0u) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let pos = clamp(px + vec2<i32>(x, y), vec2<i32>(0), last);
                gather_tap(&m, pos, f32((2 - abs(x)) * (2 - abs(y))));
            }
        }
    } else {
        // A negative center is an untraced ray. Crosses_edge can also give
        // the complementary parity a real sample at a foreground boundary.
        add_tap(&m, center, depth, 4.0);
        let k = select(1, 0, extra);
        gather_tap(&m, neighbour(px + vec2<i32>(-1, -k), last), 1.0);
        gather_tap(&m, neighbour(px + vec2<i32>(1, k), last), 1.0);
        gather_tap(&m, neighbour(px + vec2<i32>(k, -1), last), 1.0);
        gather_tap(&m, neighbour(px + vec2<i32>(-k, 1), last), 1.0);
    }
    return m;
}

fn ring_tap(m: ptr<function, Moments>, p: vec2<i32>, last: vec2<i32>, staggered: bool, w: f32) {
    let full = clamp(p, vec2<i32>(0), last);
    gather_tap(m, select(full, neighbour(p, last), staggered), w);
}

// Center and the two sets of four outer taps. The interleaved kernels
// are the two halves of a separable 1:2:2:2:1 filter. Give both parities
// and a full frame the same variance of 1.5 texels² on each axis.
fn ring_weights(staggered: bool, extra: bool) -> vec3<f32> {
    if (!staggered) { return vec3<f32>(2.0, 1.5, 1.0); }
    return vec3<f32>(1.0, 0.5, select(0.25, 0.5, extra));
}

fn ring_mean(m: Moments, center: vec4<f32>, weight: f32) -> vec4<f32> {
    // The small kernel already counted a traced center four times.
    // Keep its original moments for history clipping.
    let excess = select(0.0, 4.0 - weight, center.a >= 0.0);
    return (m.sum - excess * center) / (m.weight - excess);
}

// When crossing into cloud, nearby rays can lose the entire history in
// one frame. Extend the gather by one ring only for these close views.
fn near_color(px: vec2<i32>, m: Moments, center: vec4<f32>, extra: bool, range: f32, motion: f32) -> vec4<f32> {
    let fresh = m.sum / m.weight;
    let amount = motion * (1.0 - smoothstep(300.0, 620.0, range));
    if (amount <= 0.0) { return fresh; }
    let last = vec2<i32>(textureDimensions(clouds_raw)) - 1;
    if (any(last < vec2<i32>(2))) { return fresh; }
    let staggered = u_atmo.field.sampling.w != 0u;
    let w = ring_weights(staggered, extra);
    var wide = m;
    var a = vec2<i32>(2, i32(extra));
    var b = vec2<i32>(2, select(2, -1, extra));
    for (var i = 0; i < 4; i++) {
        ring_tap(&wide, px + a, last, staggered, w.y);
        ring_tap(&wide, px + b, last, staggered, w.z);
        a = vec2<i32>(-a.y, a.x);
        b = vec2<i32>(-b.y, b.x);
    }
    return mix(fresh, ring_mean(wide, center, w.x), amount);
}

// After leaving a cloud, the newly clear ray reports very little parallax.
// Its old, nearby wisp can already have moved completely out of view.
fn cleared_sky(travel: f32, trans: f32) -> f32 {
    return smoothstep(8.0, 64.0, travel) * smoothstep(0.77, 0.97, trans);
}

fn history_clip(mean: vec4<f32>, deviation: vec4<f32>, history: vec4<f32>, shift: f32) -> f32 {
    // Four stochastic misses can surround a real wisp. Give partially
    // covered silhouettes more latitude until parallax separates the rays.
    let edge = sqrt(max(0.0, history.a * (1.0 - history.a)));
    let pad = mix(0.06 + 0.52 * edge, 0.016, shift);
    let radius = deviation * mix(2.4, 1.6, shift) + vec4<f32>(pad);
    let excess = abs(history - mean) / radius;
    let ratio = max(max(excess.x, excess.y), max(excess.z, excess.w));
    // A single factor clips along the line in premultiplied RGBA space.
    let clip = 1.0 - 1.0 / max(1.0, ratio);
    // Completely clear air replacing an opaque wall (or vice versa)
    // must discard stale history even when the camera turns in place.
    let unsupported = smoothstep(0.55, 0.96, abs(history.a - mean.a) - 2.0 * deviation.a);
    return mix(clip * mix(0.045, 0.85, shift), 1.0, unsupported);
}

fn resolve_history(m: Moments, current: vec4<f32>, history: vec4<f32>, shift: f32, trust: f32) -> vec4<f32> {
    let mean = m.sum / m.weight;
    if (history.a > 1.0) { return mean; }
    let deviation = sqrt(max(m.square / m.weight - mean * mean, vec4<f32>(0.0)));
    let clip = history_clip(mean, deviation, history, shift);
    return mix(current, history, trust * (1.0 - clip));
}

fn restore_detail(center: vec4<f32>, gain: vec2<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>) -> vec4<f32> {
    // Never turn a foreground marker into a bright or dark outline.
    if (max(max(a.a, b.a), max(c.a, d.a)) > 1.0) { return center; }
    let restored = center + gain.x * (2.0 * center - a - b) + gain.y * (2.0 * center - c - d);
    return vec4<f32>(max(restored.rgb, vec3<f32>(0.0)), clamp(restored.a, 0.0, 1.0));
}

// A fractional bilinear shift f adds f(1-f) texels² of variance each
// frame. Compensate part of it along each axis while the depth is reliable.
fn cloud_history(uv: vec2<f32>, res: vec2<f32>, shift: f32) -> vec4<f32> {
    let center = textureSampleLevel(clouds_prev, clamp_sampler, uv, 0.0);
    let f = fract(uv * res - 0.5);
    let gain = 0.42 * f * (vec2<f32>(1.0) - f) * (1.0 - shift);
    if (center.a >= 1.0 || max(gain.x, gain.y) < 0.002) { return center; }
    let dx = vec2<f32>(1.0 / res.x, 0.0);
    let dy = vec2<f32>(0.0, 1.0 / res.y);
    return restore_detail(center, gain,
        textureSampleLevel(clouds_prev, clamp_sampler, uv - dx, 0.0),
        textureSampleLevel(clouds_prev, clamp_sampler, uv + dx, 0.0),
        textureSampleLevel(clouds_prev, clamp_sampler, uv - dy, 0.0),
        textureSampleLevel(clouds_prev, clamp_sampler, uv + dy, 0.0));
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.clip.xy);
    let cloud_res = textureDimensions(clouds_raw);
    let staggered = u_atmo.field.sampling.w != 0u;
    let row = cloud_row(px.y);
    let extra = staggered && (px.x & 1) != row.parity;
    let x = packed_column(px.x, row);
    let coord = vec2<i32>(select(px.x, x, staggered), px.y);
    let center = textureLoad(clouds_raw, coord, 0);
    let depth = textureLoad(cloud_depth_flash, coord, 0).r;
    // A foreground hole must survive bilinear taps even on the first frame.
    if (depth < 0.0) { return BLOCKED_CLOUD; }
    let m = gather(px, vec2<i32>(cloud_res) - 1, center, depth, extra);
    if (m.weight == 0.0) { return BLOCKED_CLOUD; }
    // Match the opacity-weighted disparity of the raymarch. A clear center
    // and a missing one should follow the same neighbouring cloud edge.
    let range = select(18000.0, 1000.0 * (m.weight - m.sum.a) / max(m.disparity, 1e-8), m.disparity > 0.0);
    let age = f32(u_atmo.field.sampling.z);
    if (age == 0.0) { return near_color(px, m, center, extra, range, 1.0); }
    let rd = normalize(world_from_uv_depth(in.uv, 1.0));
    let pos = rd * range;
    let velocity = cloud_motion(pos);
    let p_reproj = pos - vec3<f32>(velocity * u_atmo.field.state.x, 0.0);
    let prev_clip = u_atmo.prev_clip_from_curr_enu * vec4<f32>(p_reproj, 1.0);
    // Subtract pure rotation. The remaining translation includes advection
    // and is scaled by the previous projection along the two screen axes.
    let prev_ray = u_atmo.prev_clip_from_curr_enu * vec4<f32>(rd, 0.0);
    let travel = length(prev_clip.xyw - range * prev_ray.xyw);
    let motion = max(1.0 - smoothstep(0.0, 3.0, age), smoothstep(2.0, 15.0, travel));
    let fresh = near_color(px, m, center, extra, range, motion);
    let missing = center.a < 0.0;
    let curr = select(center, fresh, missing);
    // Beyond a few optical depths in rain the new sample is almost
    // entirely airlight. Accumulating older, darker light leaves a band
    // at the horizon during a descent through cloud base.
    let fog = smoothstep(0.00032, MIST_EXTINCTION, u_atmo.weather_params.z);
    let obscured = fog * smoothstep(1.3, 4.2, cloud_haze(mist_weight()) * range);
    if (obscured >= 1.0 || prev_clip.w <= 0.1) { return fresh; }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let prev_uv = vec2<f32>(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
    if (any(prev_uv < vec2<f32>(0.0)) || any(prev_uv > vec2<f32>(1.0))) {
        return fresh;
    }

    let res = vec2<f32>(cloud_res);
    let parallax = 0.5 * length((prev_ndc - prev_ray.xy / max(1e-4, prev_ray.w)) * res);
    let motion_px = length((prev_uv - in.uv) * res);
    let turn = smoothstep(0.2, 9.0, motion_px);
    let shift = smoothstep(0.3, 6.0, parallax);
    let history = cloud_history(prev_uv, res, shift);
    // Reprojection already removes camera rotation. Keep accumulating on
    // both parities during a bank, reducing trust mainly for translation.
    let stable = select(0.968, select(0.957, 0.983, missing), staggered);
    let trust = mix(stable - 0.018 * turn, 0.74, shift);
    let blend = min(trust, age / (age + 1.0));
    // During a descent the previous frustum can cut across the middle
    // of a nearby cloud. Fade over part of the displacement so the edge
    // cannot leave a curved seam. A still view retains the whole image.
    let margin = min(prev_uv, vec2<f32>(1.0) - prev_uv);
    let rolloff = clamp(0.65 * abs(prev_uv - in.uv), vec2<f32>(1e-6), vec2<f32>(0.085));
    let support = smoothstep(vec2<f32>(0.0), rolloff, margin);
    let confidence = min(support.x, support.y) * (1.0 - obscured) * (1.0 - cleared_sky(travel, fresh.a));
    let current = mix(curr, fresh, mix(0.65, 1.0, shift));
    return resolve_history(m, current, history, shift, blend * confidence);
}
