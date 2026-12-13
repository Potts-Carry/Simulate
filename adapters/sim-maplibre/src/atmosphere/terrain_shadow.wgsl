// Terrain relief casts the same shadows on the land and water passes.
fn world_from_uv_depth(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = u_atmo.inv_clip_from_anchor_enu * vec4<f32>(ndc, depth, 1.0);
    return h.xyz / max(abs(h.w), 1e-6) * sign(h.w);
}

fn terrain_self_shadow(p_enu: vec3<f32>, n_enu: vec3<f32>, sun_dir: vec3<f32>, uv: vec2<f32>) -> f32 {
    if (sun_dir.z <= 0.015) {
        return smoothstep(-0.02, 0.015, sun_dir.z);
    }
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
            }
        }
    }
    return mix(shadow, 1.0, smoothstep(48000.0, 90000.0, dist_m));
}
