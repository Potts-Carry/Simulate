// Reflection of sky, cloud radiance and nearby geometry.
@group(1) @binding(15) var previous_clouds: texture_2d<f32>;

fn sample_skyview_dir(rd: vec3<f32>, sun_dir: vec3<f32>) -> vec3<f32> {
    let h = max(u_atmo.observer_and_time.x * 0.001, 0.001);
    return sample_skyview(rd, sun_dir, h, u_atmo.observer_and_time.y * 0.001);
}

fn ssr_trace(origin_enu: vec3<f32>, refl_dir: vec3<f32>) -> vec4<f32> {
    if (u_atmo.cam_vel_and_quality.w < 0.5 || u_atmo.viewport_and_flags.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let origin_dist = length(origin_enu);
    if (origin_dist > 55000.0 || refl_dir.z > 0.52) {
        return vec4<f32>(0.0);
    }
    // A low eye can see kilometres of mountains across a sheltered
    // lake. Bias samples toward the reflecting point for nearby trees.
    let lake = draw.sun_color.w > 0.5;
    // A grazing lake ray picks up distant ridges. Keep the same
    // sample count, shortening the trace as the reflection points up.
    let far = select(19000.0, 36000.0, lake);
    let near = select(3100.0, 13800.0, lake);
    let max_dist = mix(far, clamp(origin_dist * 2.8, near, far), smoothstep(0.0, 0.096, refl_dir.z));
    // For unit r and 0 <= t <= max_dist, relief height is bounded by
    // t * (r.z + (|origin| + max_dist/2) / R). Leave a rounding margin.
    let upper_slope = refl_dir.z + (origin_dist + 0.5 * max_dist) * draw.surface.y;
    if (upper_slope < -1e-5) { return vec4<f32>(0.0); }
    let steps = 24u;
    var t_prev = 0.0;
    var t_curr = 0.0;
    var hit_uv = vec2<f32>(0.0);
    var hit = false;

    let min_t = clamp(origin_dist * 0.008, 1.5, 60.0);
    for (var i = 1u; i <= steps; i++) {
        let frac = f32(i) / f32(steps);
        let t = min_t + (frac * frac * frac) * (max_dist - min_t);
        let sample_p = origin_enu + refl_dir * t;
        let clip = u_atmo.curr_clip_from_enu * vec4<f32>(sample_p, 1.0);
        if (clip.w <= 0.2) {
            break;
        }
        let ndc = clip.xyz / clip.w;
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if (any(uv < vec2<f32>(0.01)) || any(uv > vec2<f32>(0.99))) {
            break;
        }
        let d_scene = textureSampleLevel(terrain_depth_tex, depth_sampler, uv, 0.0).r;
        if (d_scene > ndc.z * 1.0005 && d_scene > 0.0) {
            let h = u_atmo.inv_clip_from_anchor_enu * vec4<f32>(ndc.xy, d_scene, 1.0);
            let scene_p = h.xyz / max(abs(h.w), 1e-6) * sign(h.w);
            let gap = length(sample_p) - length(scene_p);
            let height_above_water = cloud_height(scene_p) - cloud_height(origin_enu);
            if (height_above_water > 1.1 && gap > 0.4 && gap < max(t * 0.53, 75.0)) {
                t_curr = t;
                hit_uv = uv;
                hit = true;
                break;
            }
        }
        t_prev = t;
    }
    if (!hit) {
        return vec4<f32>(0.0);
    }
    // 4-step binary refinement for razor-sharp shoreline & mountain reflection contacts.
    var lo = t_prev;
    var hi = t_curr;
    for (var b = 0u; b < 4u; b++) {
        let mid = 0.5 * (lo + hi);
        let clip = u_atmo.curr_clip_from_enu * vec4<f32>(origin_enu + refl_dir * mid, 1.0);
        let ndc = clip.xyz / max(clip.w, 0.1);
        let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let d_scene = textureSampleLevel(terrain_depth_tex, depth_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).r;
        if (d_scene > ndc.z && d_scene > 0.0) {
            hi = mid;
            hit_uv = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
        } else {
            lo = mid;
        }
    }
    let edge = smoothstep(0.0, 0.08, hit_uv.x) * (1.0 - smoothstep(0.92, 1.0, hit_uv.x))
             * smoothstep(0.0, 0.08, hit_uv.y) * (1.0 - smoothstep(0.92, 1.0, hit_uv.y));
    let col = max(textureSampleLevel(scene_pre_water, skyview_sampler, hit_uv, 0.0).rgb, vec3<f32>(0.0));
    let up_fade = 1.0 - smoothstep(0.32, 0.52, refl_dir.z);
    // A ray near the trace limit has no reliable neighbours outside it.
    // Fade out over the last few steps to avoid a staircase in the sky.
    let reach = 1.0 - smoothstep(0.66, 1.0, hi / max_dist);
    // Compare to the curved surface at the hit, in local metres.
    let curvature = dot(origin_enu.xy + refl_dir.xy * (0.5 * hi), refl_dir.xy) * draw.surface.y;
    let relief = smoothstep(0.1, 2.5, hi * (refl_dir.z + curvature));
    return vec4<f32>(col, edge * up_fade * reach * relief * 0.99);
}

// Project a reflected ray into the last completed cloud accumulation.
// Its RGB already contains in-scattered radiance and alpha is the remaining
// transmittance. Outside the view or on a reset use the live density field.
fn reflected_cloud(p: vec3<f32>, r: vec3<f32>, clear: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    if (textureDimensions(previous_clouds).x < 2u || r.z <= 0.015
        || u_atmo.cam_vel_and_quality.w < 0.5 || u_atmo.field.up.w < 0.5) { return fallback; }
    let layer = u_atmo.cloud_params;
    let h = mix(layer.y, layer.z, 0.34) - cloud_height(p);
    let t = clamp(h / max(r.z, 0.02), 450.0, 76000.0);
    let pos = p + r * t - vec3<f32>(transport_en() * u_atmo.field.state.x, 0.0);
    let clip = u_atmo.prev_clip_from_curr_enu * vec4<f32>(pos, 1.0);
    if (clip.w < 0.1) { return fallback; }
    let uv = 0.5 + clip.xy / clip.w * vec2<f32>(0.5, -0.5);
    let border = min(uv, 1.0 - uv);
    // As the observer nears cloud base the projection becomes singular:
    // a thin horizon strip would stretch across the entire sea.
    let separation = length(p) / t;
    let confidence = smoothstep(0.0, 0.079, min(border.x, border.y))
        * smoothstep(0.012, 0.055, r.z) * (1.0 - smoothstep(0.11, 0.54, separation));
    if (confidence <= 0.0) { return fallback; }
    let cloud = textureSampleLevel(previous_clouds, skyview_sampler, uv, 0.0);
    // A foreground silhouette in the previous frame hid this part of the sky.
    if (cloud.a > 1.0) { return fallback; }
    return mix(fallback, clear * cloud.a + cloud.rgb, confidence);
}

@group(1) @binding(16) var airframe_map: texture_2d<f32>;
@group(1) @binding(17) var<uniform> mirror: MirrorView;

// Intersect the perturbed reflection ray with the plane through the
// airframe centre, horizontal up close. A flat surface
// projects every point along the exact mirrored line of sight.
fn reflect_aircraft(p: vec3<f32>, r: vec3<f32>, sea: Sea, env: vec3<f32>) -> vec3<f32> {
    let radius = mirror.bounds.w;
    // Match the receiving body by its mean plane, independent of a crest's height.
    if (radius <= 0.0 || abs(draw.surface.z - mirror.axis_level.w) > 1.9) { return env; }
    let axis = mirror.axis_level.xyz;
    let facing = dot(axis, r);
    if (facing <= 0.0) { return env; }
    let t = dot(mirror.bounds.xyz - p, axis) / facing;
    if (t <= 0.0) { return env; }
    let weight = (1.0 - smoothstep(70.0, 150.0, t + length(p)))
        * (1.0 - smoothstep(0.08, 0.25, sea.roughness));
    if (weight <= 0.0) { return env; }
    let clip = mirror.clip_from_enu * vec4<f32>(p + r * t, 1.0);
    if (clip.w <= 0.0) { return env; }
    let uv = 0.5 + clip.xy / clip.w * vec2<f32>(0.5, -0.5);
    if (any(abs(uv - 0.5) > vec2<f32>(0.5))) { return env; }
    let fade = weight * exp(-t * u_atmo.weather_params.z);
    let blur = min(0.039, sea.roughness * sea.roughness * t / radius * 0.85 + 0.004);
    let a = vec2<f32>(0.38, 0.92) * blur;
    let b = vec2<f32>(a.y, -a.x);
    let image = (textureSampleLevel(airframe_map, skyview_sampler, uv + a, 0.0)
        + textureSampleLevel(airframe_map, skyview_sampler, uv - a, 0.0)
        + textureSampleLevel(airframe_map, skyview_sampler, uv + b, 0.0)
        + textureSampleLevel(airframe_map, skyview_sampler, uv - b, 0.0)) * 0.25;
    return env * (1.0 - image.a * fade) + image.rgb * fade;
}

// The reflection cone covers an ellipse on a horizontal cloud layer.
// Reflections turn twice as far as the facets that produce them.
fn cloud_footprint_radius(height: f32, slope: f32, roughness: f32) -> f32 {
    let s = max(0.04, slope);
    return 2.0 * max(0.0, height) * roughness / (s * sqrt(s));
}

// Outside the previous view, use one filtered sample per deck. A wide
// footprint approaches the layer mean. Keep the three-dimensional
// shadow field for localized storms, which can span many heights.
fn reflected_cover(p: vec3<f32>, dir: vec3<f32>, roughness: f32) -> f32 {
    if (u_atmo.field.up.w < 0.5) { return 0.0; }
    let z = cloud_height(p);
    if (u_atmo.field.vortex.x > 0.0 || u_atmo.field.north.w > 0.0) {
        let h = mix(u_atmo.cloud_params.y, u_atmo.cloud_params.z, 0.35) - z;
        let blur = smoothstep(150.0, 4200.0, cloud_footprint_radius(h, dir.z, roughness));
        return mix(1.0 - field_shadow(p, dir), draw.weather.z, blur);
    }
    var trans = 1.0;
    for (var i = 0u; i < u32(u_atmo.field.east.w); i++) {
        let layer = u_atmo.field.decks[i];
        if (z >= layer.z || layer.x <= 0.0) { continue; }
        let level = mix(max(z, layer.y), layer.z, 0.34);
        let h = (level - layer.y) / (layer.z - layer.y);
        let radius = cloud_footprint_radius(level - z, dir.z, roughness);
        let blur = smoothstep(200.0, 3150.0, radius);
        var coverage = layer.x;
        if (blur < 1.0) {
            let pos = p + dir * ((level - z) / max(0.04, dir.z));
            let q = deck_coordinate(pos, layer, h);
            let deck = deck_shape(q, pos, layer, h, radius);
            let spread = 0.047 + 0.00013 * radius;
            let local = smoothstep(0.055 - spread, 0.055 + spread, deck.x);
            coverage = mix(local, layer.x, blur);
        }
        trans *= 1.0 - coverage;
    }
    return 1.0 - trans;
}

// Share of the sky hidden from the sea in a cyclone's eye by the wall around it.
fn eyewall_cover(p: vec3<f32>, dir: vec3<f32>) -> f32 {
    let storm = u_atmo.field.vortex;
    let eye = u_atmo.field.cyclone;
    let d = p.xy - eye.xy;
    let inside = 0.92 * eye.z;
    let c = dot(d, d) - inside * inside;
    if (storm.x <= 0.0 || c >= 0.0) { return 0.0; }
    let level = max(length(dir.xy), 0.001);
    let b = dot(d, dir.xy / level);
    let height = (sqrt(b * b - c) - b) * dir.z / level;
    return (1.0 - smoothstep(0.55 * storm.x, 0.95 * storm.x, height)) * smoothstep(0.0, 0.18, storm.y);
}

fn reflected_light(p: vec3<f32>, v: vec3<f32>, sea: Sea, sun: vec3<f32>, sky: bool) -> vec3<f32> {
    // The reflected cone spans a broad patch of sky. Resolve its central
    // direction on the mean surface and retain more ripple up close.
    let broad = mix(0.36, 0.055, smoothstep(300.0, 6800.0, length(p)));
    let mean = normalize(vec3<f32>(p.xy * draw.surface.y, 1.0));
    let ray = reflect(-v, normalize(mix(mean, sea.normal, broad)));
    let r = normalize(vec3<f32>(ray.xy, max(ray.z, 0.015)));
    var env = mix(draw.sky_horizon.rgb, draw.sky_zenith.rgb, sqrt(max(r.z, 0.0)));
    if (sky) {
        let wall = draw.sky_horizon.rgb * 0.30 + draw.sun_color.rgb * (0.05 + 0.10 * max(sun.z, 0.0));
        let radiance = mix(weather_sky(r, sample_skyview_dir(r, sun)), wall, eyewall_cover(p, r));
        // Only long waves resolve cloud structure. Shorter slopes are
        // already represented by the width of the reflection cone.
        let dir = normalize(mix(reflect(-v, mean), r, 0.72));
        let cloud_weight = smoothstep(0.04, 0.24, dir.z);
        var cloud = 0.0;
        if (cloud_weight > 0.0) {
            cloud = reflected_cover(p, dir, sea.roughness) * cloud_weight;
        }
        let cloud_rgb = draw.sky_horizon.rgb * 0.56 + draw.sun_color.rgb * (0.12 + 0.24 * max(sun.z, 0.0));
        let contrast = 1.0 - smoothstep(0.05, 0.21, sea.roughness) * 0.74;
        let fallback = mix(radiance, cloud_rgb, cloud * 0.80 * contrast);
        let reflected = reflected_cloud(p, dir, radiance, fallback);
        let blur_sky = smoothstep(0.082, 0.17, sea.roughness);
        let loss_sky = select(0.86, 0.30, draw.sun_color.w > 0.5);
        env = mix(reflected, fallback, blur_sky * loss_sky);
        // Sky lookup clamps to the horizon. Trace relief along the real
        // specular direction, including shallow slopes over curved lakes.
        // The slope variance folded into the distant glitter lobe does
        // not erase a whole mountainside reflected at grazing incidence.
        let blur = smoothstep(0.065, 0.225, sea.roughness);
        let loss = select(1.0, 0.33, draw.sun_color.w > 0.5);
        let weight = 1.0 - loss * blur;
        if (weight > 0.0) {
            let ssr = ssr_trace(p, ray);
            env = mix(env, ssr.rgb, ssr.a * weight);
        }
        let image_ray = reflect(-v, normalize(mix(mean, sea.normal, 0.57)));
        env = reflect_aircraft(p, image_ray, sea, env);
    }
    return env;
}
