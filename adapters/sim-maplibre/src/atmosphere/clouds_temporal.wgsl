// Temporal reprojection with 3x3 neighborhood clamping and disocclusion rejection for volumetric clouds.

@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var clouds_raw: texture_2d<f32>;
@group(0) @binding(2) var clouds_prev: texture_2d<f32>;
@group(0) @binding(3) var cloud_depth_flash: texture_2d<f32>;
@group(0) @binding(5) var clamp_sampler: sampler;
@group(0) @binding(7) var<uniform> hist_valid: vec4<f32>;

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

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    let curr = textureSampleLevel(clouds_raw, clamp_sampler, in.uv, 0.0);
    if (hist_valid.x < 0.5) {
        return curr;
    }

    let dist = 1000.0 * textureLoad(cloud_depth_flash, vec2<i32>(in.clip.xy), 0).r;
    // A jittered step may miss a fine cloud on alternate frames. Keep
    // accumulating its neighbours during slow motion instead of flickering.
    let empty = dist <= 1.0 || curr.a > 0.9999;
    let rd = normalize(world_from_uv_depth(in.uv, 1.0));
    let pos = rd * select(dist, 18000.0, empty);
    let velocity = cloud_motion(pos);
    let p_reproj = pos - vec3<f32>(velocity * u_atmo.field.state.x, 0.0);
    let prev_clip = u_atmo.prev_clip_from_curr_enu * vec4<f32>(p_reproj, 1.0);
    if (prev_clip.w <= 0.1) {
        return curr;
    }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let prev_uv = vec2<f32>(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
    if (any(prev_uv < vec2<f32>(0.0)) || any(prev_uv > vec2<f32>(1.0))) {
        return curr;
    }

    let cloud_res = vec2<f32>(textureDimensions(clouds_raw));
    let texel = vec2<f32>(1.0) / cloud_res;
    var n_min = curr;
    var n_max = curr;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let s = textureSampleLevel(clouds_raw, clamp_sampler, in.uv + vec2<f32>(f32(dx), f32(dy)) * texel, 0.0);
            n_min = min(n_min, s);
            n_max = max(n_max, s);
        }
    }
    let pad = (n_max - n_min) * 0.25 + vec4<f32>(0.015);
    let prev_sample = clamp(
        textureSampleLevel(clouds_prev, clamp_sampler, prev_uv, 0.0),
        max(n_min - pad, vec4<f32>(0.0)),
        n_max + pad,
    );
    let motion_px = length((prev_uv - in.uv) * cloud_res);
    let motion = smoothstep(0.0, 13.0, motion_px);
    let changed = smoothstep(0.22, 0.78, abs(curr.a - prev_sample.a));
    let disoccluded = changed * smoothstep(0.22, 4.0, motion_px);
    let blend = mix(0.88, 0.45, motion) * (1.0 - 0.91 * disoccluded);
    return mix(curr, prev_sample, blend);
}
