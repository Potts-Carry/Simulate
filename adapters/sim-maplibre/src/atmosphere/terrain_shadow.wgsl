// Terrain relief casts the same shadows on the land and water passes.
fn world_from_uv_depth(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = u_atmo.inv_clip_from_anchor_enu * vec4<f32>(ndc, depth, 1.0);
    return h.xyz / max(abs(h.w), 1e-6) * sign(h.w);
}

// Direct light left by the search through the picture, which can miss or mistake a ridge.
const RELIEF_FLOOR: f32 = 0.36;
// Direct light left by the tables, as dark as the shade under trees.
const MOUNTAIN_FLOOR: f32 = 0.06;

fn terrain_visibility(nearby: f32, p: vec3<f32>, normal: vec3<f32>, sun: vec3<f32>, uv: vec2<f32>) -> f32 {
    if (nearby <= MOUNTAIN_FLOOR) { return nearby; }
    let far = mountain_light(p);
    // The tables end with the last sunlight. Fade there, so that no shadow vanishes at once.
    let floor_light = mix(1.0, MOUNTAIN_FLOOR, smoothstep(0.005, 0.03, sun.z));
    let visible = min(nearby, mix(floor_light, 1.0, far.x));
    // Below the daylight threshold the horizon curve can fall below the floor.
    if (sun.z <= 0.015) { return min(visible, smoothstep(-0.02, 0.015, sun.z)); }
    // Far off, the tables show all that a pixel can. Close by, the picture has finer relief.
    let fine = 1.0 - far.y * smoothstep(9000.0, 14000.0, length(p));
    if (visible <= RELIEF_FLOOR + 0.004 || fine <= 0.0) { return visible; }
    return min(visible, mix(1.0, terrain_self_shadow(p, normal, sun, uv), fine));
}

fn terrain_self_shadow(p_enu: vec3<f32>, n_enu: vec3<f32>, sun_dir: vec3<f32>, uv: vec2<f32>) -> f32 {
    let dist_m = length(p_enu);
    if (dist_m > 90000.0) {
        return 1.0;
    }
    let range_m = clamp(dist_m * 0.42, 220.0, 6200.0);
    let steps = 16u;
    let texel = dist_m / u_atmo.viewport_and_flags.y;
    let start_p = p_enu + n_enu * max(texel * 1.25, 1.2);
    var shadow = 1.0;
    let jitter = fract(52.9829189 * fract(dot(uv * u_atmo.viewport_and_flags.xy, vec2<f32>(0.06711056, 0.00583715))));

    for (var i = 0u; i < steps; i++) {
        let frac = (f32(i) + 0.35 + 0.55 * jitter) / f32(steps);
        let t = frac * frac * range_m;
        let sample_p = start_p + sun_dir * t;
        let clip = u_atmo.curr_clip_from_enu * vec4<f32>(sample_p, 1.0);
        if (clip.w <= 0.1) {
            continue;
        }
        let ndc = clip.xyz / clip.w;
        let s_uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if (any(s_uv < vec2<f32>(0.002)) || any(s_uv > vec2<f32>(0.998))) {
            continue;
        }
        let d_scene = textureSampleLevel(terrain_depth_tex, depth_sampler, s_uv, 0.0).r;
        // Reversed depth falls as 1 / distance. A fixed bias in clip
        // space loses even kilometre-scale mountain shadows at altitude.
        if (d_scene > ndc.z && ndc.z > 0.0) {
            let hit_p = world_from_uv_depth(s_uv, d_scene);
            let gap = length(sample_p) - length(hit_p);
            let relief = hit_p.z - p_enu.z;
            let max_thickness = max(range_m * 0.38, 180.0);
            if (relief > max(3.0 * texel, 5.0) && gap > 0.0 && gap < max_thickness) {
                let border = min(s_uv, vec2<f32>(1.0) - s_uv);
                let edge_fade = smoothstep(0.0, 0.08, min(border.x, border.y));
                let penumbra = max(3.0 * texel + 0.009 * t, 4.0);
                let overlap = 1.0 - smoothstep(0.58 * max_thickness, max_thickness, gap);
                let occ = smoothstep(0.0, penumbra, gap) * edge_fade * overlap;
                shadow = min(shadow, 1.0 - 0.64 * occ);
                if (shadow <= RELIEF_FLOOR) { break; }
            }
        }
    }
    return mix(shadow, 1.0, smoothstep(48000.0, 90000.0, dist_m));
}


// Average four bilinear depth comparisons. Fade before reaching the edge
// of the light's frustum or the end of the detailed tree geometry.
fn local_visibility(p: vec3<f32>, sun: vec3<f32>) -> f32 {
    let size = f32(textureDimensions(sun_depth).x);
    if (size < 2.0 || sun.z < 0.01 || dot(p,p) > 490000.0) { return 1.0; }
    let clip = sun_clip(p, sun);
    let fade = smoothstep(0.01, 0.14, sun.z)
        * (1.0 - smoothstep(0.74, 0.99, max(abs(clip.x), abs(clip.y))))
        * (1.0 - smoothstep(315.0, 475.0, length(p)));
    if (fade <= 0.0) { return 1.0; }
    let uv = 0.5 + clip.xy * vec2<f32>(0.5, -0.5);
    let ref_depth = clip.z + 1.1 / 4000.0;
    let a = vec2<f32>(0.62, 0.28) / size;
    let b = vec2<f32>(-a.y, a.x);
    let visibility = textureSampleCompareLevel(sun_depth, sun_test, uv - a, ref_depth)
        + textureSampleCompareLevel(sun_depth, sun_test, uv + a, ref_depth)
        + textureSampleCompareLevel(sun_depth, sun_test, uv - b, ref_depth)
        + textureSampleCompareLevel(sun_depth, sun_test, uv + b, ref_depth);
    return mix(1.0, visibility * 0.25, 0.94 * fade);
}
