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

struct Neighbourhood {
    color: vec4<f32>,
    mean: vec4<f32>,
    low: vec4<f32>,
    high: vec4<f32>,
    depth_px: vec2<i32>,
    missing: bool,
};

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
        return Neighbourhood(color, mean / 9.0, low, high, px, false);
    }

    // Diagonals surround a primary sample. The four axial neighbours
    // surround a complementary one. All four always contain traced rays.
    let extra = (px.x & 1) != cloud_parity(px.y);
    let coord = vec2<i32>(px.x / 2 + select(0, cloud_split(px.y), extra), px.y);
    let center = textureLoad(clouds_raw, coord, 0);
    let missing = center.a < 0.0;
    let k = select(1, 0, extra);
    let a = neighbour(px + vec2<i32>(-1, -k), last);
    let b = neighbour(px + vec2<i32>(1, k), last);
    let c = neighbour(px + vec2<i32>(k, -1), last);
    let d = neighbour(px + vec2<i32>(-k, 1), last);
    let ca = textureLoad(clouds_raw, a, 0);
    let cb = textureLoad(clouds_raw, b, 0);
    let cc = textureLoad(clouds_raw, c, 0);
    let cd = textureLoad(clouds_raw, d, 0);
    let mean = (ca + cb + cc + cd) * 0.25;
    let color = select(center, mean, missing);
    let low = min(color, min(min(ca, cb), min(cc, cd)));
    let high = max(color, max(max(ca, cb), max(cc, cd)));
    // Reproject from the most opaque contributing neighbour. Empty sky
    // has zero depth and must not pull a cloud boundary towards the eye.
    let ab = select(a, b, ca.a > cb.a);
    let cd_px = select(c, d, cc.a > cd.a);
    let dense = select(ab, cd_px, min(ca.a, cb.a) > min(cc.a, cd.a));
    return Neighbourhood(color, mean, low, high, select(coord, dense, missing), missing);
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.clip.xy);
    let cloud_res = textureDimensions(clouds_raw);
    let local = gather(px, vec2<i32>(cloud_res) - 1);
    let curr = local.color;
    let contrast = smoothstep(0.08, 0.78, local.high.a - local.low.a);
    let fresh = mix(curr, local.mean, 0.48 + 0.25 * contrast);
    let dist = 1000.0 * textureLoad(cloud_depth_flash, local.depth_px, 0).r;
    // Tag foreground holes even on the first frame. A clear sky value here
    // would leave dark copies of a moving wing behind it. The out-of-range
    // transmittance survives bilinear taps with >1/16 occluder coverage.
    if (dist < 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 16.0); }
    if (u_atmo.field.sampling.z == 0u) { return fresh; }
    // A jittered step may miss a fine cloud on alternate frames. Keep
    // accumulating its neighbours during slow motion instead of flickering.
    let range = select(dist, 18000.0, dist <= 1.0 || curr.a > 0.9999);
    // Beyond a few optical depths in rain the new sample is almost
    // entirely airlight. Accumulating older, darker light leaves a band
    // at the horizon during a descent through cloud base.
    let fog = smoothstep(0.00032, MIST_EXTINCTION, u_atmo.weather_params.z);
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

    // Project the direction at infinity (w = 0) to remove the part of
    // screen motion caused solely by the camera turning.
    let res = vec2<f32>(cloud_res);
    let prev_ray = u_atmo.prev_clip_from_curr_enu * vec4<f32>(rd, 0.0);
    let parallax = 0.5 * length((prev_ndc - prev_ray.xy / max(1e-4, prev_ray.w)) * res);
    let motion_px = length((prev_uv - in.uv) * res);
    let turn = smoothstep(0.2, 9.0, motion_px);
    let shift = smoothstep(0.3, 8.0, parallax);
    let motion = max(shift, turn);

    // Stochastic coverage at a thin cloud edge can change even when the
    // same volume remains in view. Reject history only when the neighbourhood
    // no longer supports it. Rotation alone does not invalidate cloud depth.
    let history = textureSampleLevel(clouds_prev, clamp_sampler, prev_uv, 0.0);
    if (history.a > 1.0) { return fresh; }
    let extent = local.high - local.low;
    let pad = extent * 0.46 + vec4<f32>(mix(0.042, 0.012, shift));
    let bounded = clamp(history, max(local.low - pad, vec4<f32>(0.0)), local.high + pad);
    // Clip along the segment joining the two estimates. Independently
    // clamping RGB and transmittance introduces bright or dark fringes.
    let excess = abs(history - bounded) / max(abs(history - fresh), vec4<f32>(1e-5));
    let clip = max(max(excess.r, excess.g), max(excess.b, excess.a));
    // Give direct rays more weight than interpolated checkerboard holes.
    let staggered = select(0.936, 0.985, local.missing);
    let stable = select(0.956, staggered, u_atmo.field.sampling.w != 0u);
    let near = (1.0 - smoothstep(80.0, 480.0, dist)) * (1.0 - curr.a);
    let trust = mix(mix(stable, 0.85, turn), 0.69 + 0.08 * near, shift);
    // Average the first few frames after a cut. High steady-state weights
    // applied immediately would freeze the very first noisy frame.
    let age = f32(u_atmo.field.sampling.z);
    let blend = min(trust, age / (age + 1.0)) * (1.0 - clip * mix(0.25, 0.8, motion));
    // During a descent the previous frustum can cut across the middle
    // of a nearby cloud. Fade over part of the displacement so the edge
    // cannot leave a curved seam. A still view retains the whole image.
    let margin = min(prev_uv, vec2<f32>(1.0) - prev_uv);
    let rolloff = clamp(0.65 * abs(prev_uv - in.uv), vec2<f32>(1e-6), vec2<f32>(0.085));
    let support = smoothstep(vec2<f32>(0.0), rolloff, margin);
    let confidence = min(support.x, support.y) * (1.0 - obscured);
    let current = mix(curr, fresh, max(0.33, motion));
    return mix(current, history, blend * confidence);
}
