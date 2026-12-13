// OSM vector water depth/stencil cutout + next-gen 3-cascade JONSWAP wave spectrum,
// shoreline Beer-Lambert optical absorption, animated surf foam, backlit crest SSS,
// 24-step SSR + live Hillaire SkyViewLUT/cloud reflection, and unified aerial haze.

fn encode_output(linear_rgb: vec3<f32>) -> vec3<f32> {
    let clamped = clamp(linear_rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if (TARGET_ENCODES) {
        return clamped;
    }
    let low = clamped * 12.92;
    let high = 1.055 * pow(clamped, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(high, low, clamped <= vec3<f32>(0.0031308));
}

fn gentle_shoulder(x: vec3<f32>) -> vec3<f32> {
    return x / (vec3<f32>(1.0) + max(x - vec3<f32>(0.85), vec3<f32>(0.0)) * 0.45);
}

struct WaterDraw {
    clip_from_tile: mat4x4<f32>,
    enu_from_tile: mat4x4<f32>,
    sun: vec4<f32>,
    moon: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    sun_color: vec4<f32>, // w = is_inland_lake (> 0.5)
    weather: vec4<f32>,
    water_opt: vec4<f32>,
    surface: vec4<f32>, // active vector radius, reciprocal planet radius, reserved
};

@group(0) @binding(0) var<uniform> draw: WaterDraw;

@group(1) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(1) @binding(1) var wave_c0: texture_2d<f32>;
@group(1) @binding(2) var wave_c1: texture_2d<f32>;
@group(1) @binding(3) var wave_c2: texture_2d<f32>;
@group(1) @binding(4) var scene_pre_water: texture_2d<f32>;
@group(1) @binding(5) var terrain_depth_tex: texture_2d<f32>;
@group(1) @binding(6) var skyview_lut: texture_2d<f32>;
@group(1) @binding(7) var weather_2d: texture_2d<f32>;
@group(1) @binding(8) var repeat_sampler: sampler;
@group(1) @binding(9) var skyview_sampler: sampler;
@group(1) @binding(10) var depth_sampler: sampler;
@group(1) @binding(11) var base_3d: texture_3d<f32>;

struct WaterVertexIn {
    @location(0) position: vec3<f32>,
    @location(1) shore_dist_m: f32,
};

struct WaterVertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_enu: vec3<f32>,
    @location(1) shore_dist_m: f32,
};

@vertex
fn vs_cutout(in: WaterVertexIn) -> @builtin(position) vec4<f32> {
    return draw.clip_from_tile * vec4<f32>(in.position, 1.0);
}

@vertex
fn vs_water(in: WaterVertexIn) -> WaterVertexOut {
    var out: WaterVertexOut;
    out.clip = draw.clip_from_tile * vec4<f32>(in.position, 1.0);
    out.world_enu = (draw.enu_from_tile * vec4<f32>(in.position, 1.0)).xyz;
    out.shore_dist_m = in.shore_dist_m;
    return out;
}

fn hash2(cell: vec2<i32>) -> f32 {
    let n = (cell.x * 374761393 + cell.y * 668265263) ^ 0x5bf03635;
    let m = (n ^ (n >> 13)) * 1274126177;
    return f32((m ^ (m >> 16)) & 0xffff) / 65535.0;
}

fn periodic_noise(wp: vec2<f32>, cell_m: f32, period_cells: i32) -> f32 {
    let scaled = wp / cell_m;
    let base = vec2<i32>(floor(scaled));
    let f = fract(scaled);
    let u = f * f * (3.0 - 2.0 * f);
    let c00 = vec2<i32>(((base.x % period_cells) + period_cells) % period_cells, ((base.y % period_cells) + period_cells) % period_cells);
    let c10 = vec2<i32>((c00.x + 1) % period_cells, c00.y);
    let c01 = vec2<i32>(c00.x, (c00.y + 1) % period_cells);
    let c11 = vec2<i32>((c00.x + 1) % period_cells, (c00.y + 1) % period_cells);
    return mix(mix(hash2(c00), hash2(c10), u.x), mix(hash2(c01), hash2(c11), u.x), u.y);
}

fn sample_skyview_dir(rd: vec3<f32>, sun_dir: vec3<f32>) -> vec3<f32> {
    let h = max(u_atmo.observer_and_time.x * 0.001, 0.001);
    return sample_skyview(rd, sun_dir, h, u_atmo.observer_and_time.y * 0.001);
}

fn ssr_trace(origin_enu: vec3<f32>, refl_dir: vec3<f32>) -> vec4<f32> {
    if (u_atmo.viewport_and_flags.x < 2.0 || u_atmo.viewport_and_flags.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let origin_dist = length(origin_enu);
    if (origin_dist > 55000.0 || refl_dir.z > 0.52) {
        return vec4<f32>(0.0);
    }
    let max_dist = clamp(origin_dist * 2.1, 1600.0, 16000.0);
    let steps = 24u;
    var t_prev = 0.0;
    var t_curr = 0.0;
    var hit_uv = vec2<f32>(0.0);
    var hit = false;

    let min_t = clamp(origin_dist * 0.02, 18.0, 120.0);
    for (var i = 1u; i <= steps; i++) {
        let frac = f32(i) / f32(steps);
        let t = min_t + (frac * frac) * max(max_dist - min_t, 50.0);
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
        if (d_scene > ndc.z * 1.0005 && d_scene > 1e-6) {
            let h = u_atmo.inv_clip_from_anchor_enu * vec4<f32>(ndc.xy, d_scene, 1.0);
            let scene_p = h.xyz / max(abs(h.w), 1e-6) * sign(h.w);
            let gap = length(sample_p) - length(scene_p);
            let height_above_water = sample_p.z - origin_enu.z;
            if (height_above_water > 5.0 && gap > 4.0 && gap < max(t * 0.45, 220.0)) {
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
        if (d_scene > ndc.z && d_scene > 1e-6) {
            hi = mid;
            hit_uv = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
        } else {
            lo = mid;
        }
    }
    let edge = smoothstep(0.0, 0.08, hit_uv.x) * (1.0 - smoothstep(0.92, 1.0, hit_uv.x))
             * smoothstep(0.0, 0.08, hit_uv.y) * (1.0 - smoothstep(0.92, 1.0, hit_uv.y));
    let col = max(textureSampleLevel(scene_pre_water, skyview_sampler, hit_uv, 0.0).rgb, vec3<f32>(0.0));
    let up_fade = smoothstep(-0.02, 0.043, refl_dir.z) * (1.0 - smoothstep(0.19, 0.52, refl_dir.z));
    // A ray near the trace limit has no reliable neighbours outside it.
    // Fade out over the last few steps to avoid a staircase in the sky.
    let reach = 1.0 - smoothstep(0.66, 1.0, hi / max_dist);
    let relief = smoothstep(1.0, 13.0, hi * refl_dir.z);
    return vec4<f32>(col, edge * up_fade * reach * relief * 0.92);
}

struct Sea {
    normal: vec3<f32>,
    roughness: f32,
    foam: f32,
    crest: f32,
    texture: f32,
};

// Integrate along the long axis of a projected pixel at grazing angles.
// Cap the tap spacing before the octave fades out to avoid aliasing again
// if neighbouring taps span more than the shortest wavelength.
fn wave_sample(waves: texture_2d<f32>, uv: vec2<f32>, axis: vec2<f32>) -> vec4<f32> {
    let center = textureSampleLevel(waves, repeat_sampler, uv, 0.0);
    let span = length(axis);
    if (span <= 0.018 || u_atmo.cam_vel_and_quality.w < 0.5) {
        return center;
    }
    let shift = axis * min(0.34, 0.041 / span);
    let left = textureSampleLevel(waves, repeat_sampler, uv - shift, 0.0);
    let right = textureSampleLevel(waves, repeat_sampler, uv + shift, 0.0);
    return mix(center, (center + left + right) / 3.0, smoothstep(0.018, 0.070, span));
}

// The three periodic slope maps and the domain warp share the CPU's
// 16384 m wrap. Filter by the pixel's footprint on the water plane, moving
// unresolved energy into the glint lobe as the aircraft gains height.
fn sea_state(p: vec2<f32>, view: vec3<f32>, shore: f32, footprint: f32, axis: vec2<f32>, wind: f32, lake: bool) -> Sea {
    var wp = draw.water_opt.yz + p * draw.water_opt.w;
    let t = draw.sky_zenith.w;
    let field = periodic_noise(wp, 512.0, 32);
    let gust = periodic_noise(wp + vec2<f32>(372.0, -172.0), 128.0, 128);
    let band = 1.0 - smoothstep(10.0, 64.0, footprint);
    let wavelet = mix(0.5, periodic_noise(wp - vec2<f32>(42.0, 68.0), 32.0, 512), band);
    let aeration = periodic_noise(wp + vec2<f32>(0.4, -0.18) * t, 4.0, 4096);
    let bubbles = mix(wavelet, aeration, 0.72 * (1.0 - smoothstep(0.4, 6.0, footprint)));
    let warp = (vec2<f32>(field, gust) - 0.5) * 57.0 + (wavelet - 0.5) * 12.0;
    let relief = smoothstep(2.0, 36.0, shore) * (1.0 - smoothstep(1.5, 8.0, footprint));
    if (relief > 0.0 && !lake) {
        // One height correction along the view ray. At low altitude the
        // sloping face hides more of the trough on the far side of a crest.
        let height = textureSampleLevel(wave_c0, repeat_sampler, (wp + warp) / 256.0, 0.0).z;
        wp += view.xy * (relief * clamp(height, -2.8, 2.8) / max(view.z, 0.24)) * draw.water_opt.w;
    }
    let uv = wp + warp;
    let drift = vec2<f32>(wavelet, bubbles) - vec2<f32>(0.5);
    let swell = wave_sample(wave_c0, uv / 256.0, axis / 256.0);
    let short = wave_sample(wave_c1, (wp - warp * 0.37 + drift * 1.27) / 64.0, axis / 64.0);
    let ripple = wave_sample(wave_c2, (uv + drift.yx * 0.68 - vec2<f32>(5.4, 11.7)) / 8.0, axis / 8.0);
    let coarse = inverseSqrt(1.0 + pow(footprint / 17.0, 4.0));
    let medium = inverseSqrt(1.0 + pow(footprint / 4.2, 3.0));
    let fine = inverseSqrt(1.0 + pow(footprint / 0.55, 3.0));
    let local_sea = sqrt((wind + 5.0) / (min(draw.weather.x, 35.0) + 5.0));
    let strength = (0.49 + 0.57 * field + 0.46 * gust) * local_sea;
    let shore_damp = mix(0.46, 1.0, smoothstep(1.0, 56.0, shore));
    let swell_gain = select(1.18, 0.30, lake) * coarse * shore_damp;
    let chop_gain = select(1.0, 0.74, lake) * medium;
    let slopes = (swell.xy * swell_gain + short.xy * chop_gain + ripple.xy * fine) * strength;
    let tilt = slopes * inverseSqrt(1.0 + 4.0 * dot(slopes, slopes));
    let n = normalize(vec3<f32>(-tilt, 1.0));
    let rough = select(0.039, 0.023, lake) + sqrt(wind) * 0.0105
        + 0.014 * (1.0 - fine) + 0.032 * (1.0 - medium) + 0.048 * (1.0 - coarse);
    let whitecaps = smoothstep(5.0, 22.0, wind) * select(1.0, 0.23, lake);
    // Average unresolved caps into broad wind streaks. A subpixel crest
    // must not flash white on a single sample at a grazing view angle.
    let fold = (swell.w * 1.24 * coarse + short.w * 0.80 * medium + ripple.w * 0.62 * fine) * strength;
    let resolved = smoothstep(0.085, 0.30, fold) * (0.31 * coarse + 0.69 * medium);
    let spray = smoothstep(14.0, 50.0, wind) * (0.025 + 0.10 * gust + 0.08 * wavelet);
    let breaking = whitecaps * (resolved + spray) * (1.0 - smoothstep(33.0, 154.0, footprint));
    // The front refracts along shore. Vary its reach with gusts and the
    // incoming swell so a straight stretch of coast doesn't get a white rim.
    let swash = shore + (wavelet - 0.5) * 7.5 + (bubbles - 0.5) * 3.2;
    let runup = 0.5 + 0.5 * sin(swash * 0.56 + 1.45 * t + swell.z * 1.8);
    let wash = smoothstep(0.47, 1.18, runup + 0.58 * (bubbles - 0.5) + fold);
    let surf = (1.0 - smoothstep(1.0, 9.0 + wind * 0.52 + 8.0 * gust, swash))
        * (0.08 + 0.79 * wash) * select(0.65, 0.11, lake) * medium;
    let foam = breaking * (0.46 + 1.05 * bubbles) + surf;
    return Sea(n, rough * mix(0.83, 1.18, gust), min(foam, 0.88),
        max(swell.z * swell_gain + short.z * chop_gain, 0.0), bubbles);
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
        let radiance = weather_sky(r, sample_skyview_dir(r, sun));
        // Only long waves resolve cloud structure. Shorter slopes are
        // already represented by the width of the reflection cone.
        let dir = normalize(mix(reflect(-v, mean), r, 0.34));
        let cloud = (1.0 - field_shadow(p, dir)) * smoothstep(0.04, 0.24, dir.z);
        let cloud_rgb = draw.sky_horizon.rgb * 0.56 + draw.sun_color.rgb * (0.12 + 0.24 * max(sun.z, 0.0));
        let contrast = 1.0 - smoothstep(0.05, 0.21, sea.roughness) * 0.74;
        env = mix(radiance, cloud_rgb, cloud * 0.80 * contrast);
        let ssr = ssr_trace(p, r);
        env = mix(env, ssr.rgb, ssr.a * (1.0 - smoothstep(0.06, 0.225, sea.roughness)));
    }
    return env;
}

// Offset the ortho return along the refracted ray through a shallow
// column. Project in clip space so the displacement follows camera roll.
// The small footprint also softens JPEG blocks around the deep-water edge.
fn seabed_return(in: WaterVertexOut, n: vec3<f32>, footprint: f32) -> f32 {
    let dims = vec2<f32>(textureDimensions(scene_pre_water));
    let delta = u_atmo.curr_clip_from_enu * vec4<f32>(-2.4 * n.xy, 0.0, 0.0);
    let ndc = in.clip.xy / dims * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0);
    let d = (delta.xy - ndc * delta.w) * (in.clip.w * 0.5) * vec2<f32>(dims.x, -dims.y);
    let q = in.clip.xy + d * min(1.0, 4.0 / max(length(d), 0.01));
    let r = mix(0.58, 1.12, smoothstep(0.4, 9.0, footprint));
    let a = vec2<f32>(r, r * 0.41);
    let b = vec2<f32>(-a.y, a.x);
    let center = clamp(q, vec2<f32>(r + 0.5), max(dims - r - 0.5, vec2<f32>(r + 0.5)));
    let sum = textureSampleLevel(scene_pre_water, skyview_sampler, (center - a) / dims, 0.0).a
        + textureSampleLevel(scene_pre_water, skyview_sampler, (center + a) / dims, 0.0).a
        + textureSampleLevel(scene_pre_water, skyview_sampler, (center - b) / dims, 0.0).a
        + textureSampleLevel(scene_pre_water, skyview_sampler, (center + b) / dims, 0.0).a;
    return 0.25 * sum;
}

// Green penetrates water farther than red. Use its measured return from
// the draped orthoimage to model submerged detail, keeping shadow and
// reflection separate. Deep water converges to a stable optical colour.
fn water_body(bottom: f32, shore: f32, sea: Sea, lake: bool) -> vec3<f32> {
    let turbidity = draw.water_opt.x;
    let ocean = mix(vec3<f32>(0.001, 0.010, 0.060), vec3<f32>(0.007, 0.045, 0.074), turbidity);
    let deep = select(ocean, vec3<f32>(0.004, 0.062, 0.090), lake);
    let shallow = select(vec3<f32>(0.021, 0.45, 0.53), vec3<f32>(0.048, 0.30, 0.32), lake);
    let return_strength = bottom * select(4.5, 0.55, lake);
    let transmission = 1.0 - exp(-max(return_strength - 0.118, 0.0));
    // A steep rocky bank can meet deep water directly. Only brighten
    // the whole shoal when the draped image also suggests a shallow bed.
    let reach = mix(0.029, 0.18, smoothstep(0.012, 0.12, bottom));
    let beach = (1.0 - smoothstep(0.0, 38.0, shore)) * select(reach, 0.04, lake);
    let visible = min(max(beach, transmission) * (0.90 + 0.20 * sea.texture), 1.0);
    let sand = smoothstep(0.30, 0.73, bottom) * select(1.0, 0.15, lake);
    return mix(deep, shallow + vec3<f32>(0.225, 0.17, 0.09) * sand, visible);
}

fn area(dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    return abs(dx.x * dy.y - dx.y * dy.x);
}

// Compare the projected area of a surface patch with the same bundle
// of solar rays at the bottom. Use a local depth estimate only after
// differentiating, so imagery seams cannot create bright caustics.
fn focusing(n: vec3<f32>, sun: vec3<f32>, bottom: f32, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let ray = refract(-sun, n, 0.751);
    let slope = ray.xy / max(-ray.z, 0.46);
    let depth = mix(3.6, 0.75, smoothstep(0.13, 0.8, bottom)) * draw.water_opt.w;
    let footprint = area(dx, dy);
    let bed = area(dx + depth * dpdx(slope), dy + depth * dpdy(slope));
    let gain = footprint / max(max(0.48 * footprint, bed), 1e-5) - 1.0;
    let resolved = 1.0 - smoothstep(0.18, 1.52, max(length(dx), length(dy)));
    let clear = smoothstep(0.10, 0.48, bottom) * (1.0 - draw.water_opt.x);
    return gain * resolved * clear * smoothstep(0.1, 0.61, sun.z);
}

struct WaterOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Coarse terrain pixels can straddle the mapped shoreline. Allow metre-scale
// DEM disagreement inside the water polygon, preserving intervening hills
// and the hardware depth test against all other geometry.
fn surface_depth(in: WaterVertexOut, lake: bool, sky: bool) -> f32 {
    // The depth resolve takes the nearest MSAA subsample. Compare with
    // the near edge of this water pixel instead of its centre.
    let near_edge = in.clip.z + 0.55 * fwidth(in.clip.z);
    if (!sky) { return in.clip.z; }
    let d = textureLoad(terrain_depth_tex, vec2<i32>(in.clip.xy), 0).r;
    if (d <= in.clip.z) { return in.clip.z; }
    if (d <= near_edge) { return min(1.0, d * 1.00001); }
    let uv = in.clip.xy / vec2<f32>(textureDimensions(terrain_depth_tex));
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = u_atmo.inv_clip_from_anchor_enu * vec4<f32>(ndc, d, 1.0);
    let hit = h.xyz / max(h.w, 1e-7);
    let separation = hit - in.world_enu;
    let margin = select(8.0, 3.0, lake);
    let overlap = separation.z < margin && length(separation.xy) < 72.0;
    return select(in.clip.z, min(1.0, d * 1.00001), overlap);
}

@fragment
fn fs_water(in: WaterVertexOut) -> WaterOut {
    let p = in.world_enu;
    let v = normalize(-p);
    let sun = normalize(draw.sun.xyz);
    let sky = u_atmo.viewport_and_flags.x > 1.0 && u_atmo.viewport_and_flags.w > 0.5;
    let lake = draw.sun_color.w > 0.5;
    let wind = min(surface_wind(p.xy, draw.weather.x), 60.0);
    let shore = clamp(in.shore_dist_m, 0.0, 500.0);
    let dx = dpdx(p.xy) * draw.water_opt.w;
    let dy = dpdy(p.xy) * draw.water_opt.w;
    let axis = select(dx, dy, length(dx) < length(dy));
    let footprint = max(mix(sqrt(length(dx) * length(dy)), length(axis), 0.42), 0.1);
    let sea = sea_state(p.xy, v, shore, footprint, axis, wind, lake);
    let nv = clamp(dot(sea.normal, v), 0.0, 1.0);
    let grazing = max(nv, 0.65 * sea.roughness);
    let fresnel = 0.0204 + 0.9796 * pow(1.0 - grazing, 5.0);
    let env = reflected_light(p, v, sea, sun, sky);
    var bottom = 0.0;
    var shadow = 1.0 - draw.weather.z * 0.72;
    if (sky) {
        bottom = seabed_return(in, sea.normal, footprint);
        let normal = normalize(vec3<f32>(p.xy * draw.surface.y, 1.0));
        let uv = in.clip.xy / vec2<f32>(textureDimensions(terrain_depth_tex));
        shadow = field_shadow(p, sun) * terrain_self_shadow(p, normal, sun, uv);
    }
    let direct = draw.sun_color.rgb * shadow;
    let daylight = max(draw.sun.w, 0.0);
    let sun_weight = 0.23 + 0.74 * sqrt(max(sun.z, 0.0));
    let focus = focusing(sea.normal, sun, bottom, dx, dy) * select(0.43, 0.10, lake);
    let illuminance = vec3<f32>(0.15, 0.25, 0.38) * daylight + direct * sun_weight * (1.0 + focus)
        + vec3<f32>(0.01, 0.015, 0.035) * draw.moon.w;
    var body = water_body(bottom, shore, sea, lake) * illuminance;
    let forward = pow(max(dot(-v, sun), 0.0), 3.0);
    body += vec3<f32>(0.016, 0.12, 0.10) * direct
        * min(sea.crest, 1.2) * (0.18 + 0.82 * forward);
    var color = mix(body, env, fresnel);
    color += solar_glitter(sea.normal, v, sun, sea.roughness, direct);
    if (draw.moon.w > 0.005) {
        let lunar = glint(sea.normal, v, normalize(draw.moon.xyz), sea.roughness);
        color += vec3<f32>(0.24, 0.38, 0.58) * (1.0 - exp(-0.03 * draw.moon.w * lunar));
    }
    let white = draw.sky_horizon.rgb * 0.65 + direct * sun_weight + vec3<f32>(draw.moon.w * 0.04);
    // Bright ortho returns can also be glint or small clouds. Concentrate
    // breakers at resolved wave crests, averaging out white foam at height.
    // Only let the photograph move a mapped coastline within the
    // resolved shore band. A tan return far offshore is not a beach.
    let margin = (1.0 - smoothstep(80.0, 125.0, shore)) * (1.0 - smoothstep(1.0, 7.0, footprint));
    let dry = smoothstep(1.18, 2.20, bottom) * select(margin, 0.0, lake);
    let reef = smoothstep(0.73, 1.22, bottom) * (1.0 - smoothstep(1.59, 2.19, bottom))
        * select(1.0, 0.0, lake);
    let comb = smoothstep(0.26, 0.92, sea.texture + sea.crest * 0.74);
    let spray = mix(0.98, 0.34, smoothstep(0.8, 9.0, footprint));
    let wash = reef * spray * (0.05 + 0.72 * comb) * (0.48 + 0.52 * smoothstep(0.0, 14.0, wind));
    color = mix(color, white, min(sea.foam + wash, 0.92));
    if (sky) {
        let trans = aerial_transmittance(length(p), -v, u_atmo.observer_and_time.x, p);
        color = color * trans + ground_scattering(-v, sun, shadow, trans);
    } else {
        let haze = 1.0 - exp(-length(p) * max(draw.sky_horizon.w, 1.0 / 36000.0));
        color = mix(color, draw.sky_horizon.rgb, haze);
    }
    let radius = length(p.xy) / max(draw.surface.x, 1.0);
    // Mapped high water and the tide in the photograph can differ by
    // metres. Let the draped beach show through the first shallow swells.
    let shallows = smoothstep(0.075, 0.28, bottom);
    let tidal = mix(5.0, 20.0, shallows) * (1.0 - smoothstep(0.6, 6.0, footprint));
    let fade_width = clamp(1.4 + 0.6 * fwidth(shore), 1.4, 5.5) + select(tidal, 0.0, lake);
    // Fade by slant range too. Otherwise a flight above the atmosphere
    // sees a circular patch of detailed water immediately below the eye.
    let detail = (1.0 - smoothstep(0.52, 0.88, radius)) * (1.0 - smoothstep(17000.0, 38000.0, length(p)));
    let wet = 0.030 + 0.065 * comb + 0.30 * sea.foam;
    let alpha = smoothstep(0.0, fade_width, shore) * detail * mix(1.0, wet, dry);
    return WaterOut(vec4<f32>(encode_output(gentle_shoulder(max(color, vec3<f32>(0.0)))), alpha),
        surface_depth(in, lake, sky));
}
