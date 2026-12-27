// Vector water surface and depth/stencil cutout. See waves.wgsl,
// coast.wgsl, optics.wgsl and reflection.wgsl for the light transport.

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
@group(1) @binding(12) var shore_map: texture_2d<f32>;
@group(1) @binding(13) var sun_depth: texture_depth_2d;
@group(1) @binding(14) var sun_test: sampler_comparison;

@group(1) @binding(18) var cabin_depth: texture_2d<f32>;
@group(1) @binding(19) var cumulus_volume: texture_3d<f32>;
@group(1) @binding(20) var cumulus_table: texture_2d_array<u32>;
@group(1) @binding(21) var mountain_tops: texture_2d_array<f32>;

// Leave an unmasked pixel around contours and narrow gaps to protect
// silhouettes at MSAA sample positions. Glass never enters the mask.
fn behind_cabin(clip: vec4<f32>) -> bool {
    if (textureDimensions(cabin_depth).x <= 1u) { return false; }
    let p = vec2<i32>(clip.xy);
    let limit = clip.w * 1.05;
    if (textureLoad(cabin_depth, p, 0).r <= limit) { return false; }
    return textureLoad(cabin_depth, p + vec2<i32>(-1, -1), 0).r > limit
        && textureLoad(cabin_depth, p + vec2<i32>( 1, -1), 0).r > limit
        && textureLoad(cabin_depth, p + vec2<i32>(-1,  1), 0).r > limit
        && textureLoad(cabin_depth, p + vec2<i32>( 1,  1), 0).r > limit;
}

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

// A single dark rock or shadow in the photograph should not cut a
// hole in a bright shelf. Pool the optical return over the first few
// metres of sea, keeping the original signal for individual bed features.
fn shelf_ring(uv: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(
        textureSampleLevel(scene_pre_water, skyview_sampler, uv - a, 0.0).a,
        textureSampleLevel(scene_pre_water, skyview_sampler, uv + a, 0.0).a,
        textureSampleLevel(scene_pre_water, skyview_sampler, uv - b, 0.0).a,
        textureSampleLevel(scene_pre_water, skyview_sampler, uv + b, 0.0).a);
}

// Detect the fringe of exposed bars in the imagery, where a high-water
// polygon can be tens of metres inland. Project both rings from metres
// into the image so their width stays fixed under bank and camera motion.
fn waterline_shelf(clip: vec4<f32>, shore: f32, footprint: f32) -> vec2<f32> {
    if (shore > 125.0 || footprint > 5.0) { return vec2<f32>(0.0); }
    let uv = clip.xy / vec2<f32>(textureDimensions(scene_pre_water));
    let ndc = (uv - 0.5) * vec2<f32>(2.0, -2.0);
    let east = u_atmo.curr_clip_from_enu[0];
    let north = u_atmo.curr_clip_from_enu[1];
    let scale = clip.w * vec2<f32>(0.5, -0.5);
    let x = (east.xy - ndc * east.w) * scale;
    let y = (north.xy - ndc * north.w) * scale;
    let samples = shelf_ring(uv, x * 6.5, y * 6.5);
    let bright = smoothstep(vec4<f32>(0.065), vec4<f32>(0.29), samples);
    let signal = smoothstep(0.09, 0.64, dot(bright, vec4<f32>(0.25)));
    let shelf = signal * (1.0 - smoothstep(12.0, 52.0, shore)) * (1.0 - smoothstep(2.0, 5.0, footprint));
    let inner = shelf_ring(uv, (x + y) * 2.2, (x - y) * 2.2);
    let outer = smoothstep(vec4<f32>(1.64), vec4<f32>(2.12), samples);
    let near = smoothstep(vec4<f32>(1.64), vec4<f32>(2.12), inner);
    let bar = dot(0.7 * outer + near, vec4<f32>(0.25));
    let weight = (1.0 - smoothstep(2.0, 5.0, footprint)) * (1.0 - smoothstep(80.0, 125.0, shore));
    return vec2<f32>(shelf, bar * weight);
}

struct WaterOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

// Coarse terrain pixels can straddle the mapped shoreline. Allow metre-scale
// DEM disagreement inside the water polygon, preserving intervening hills
// and the hardware depth test against all other geometry.
fn surface_depth(in: WaterVertexOut, lake: bool, sky: bool, depth_width: f32) -> f32 {
    // The depth resolve takes the nearest MSAA subsample. Compare with
    // the near edge of this water pixel instead of its centre.
    let near_edge = in.clip.z + 0.55 * depth_width;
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
    return shade_water(in, true);
}

@fragment
fn fs_water_cutout(in: WaterVertexOut) -> WaterOut {
    return shade_water(in, false);
}

fn shade_water(in: WaterVertexOut, blended: bool) -> WaterOut {
    let p = in.world_enu;
    let sky = u_atmo.viewport_and_flags.x > 1.0 && u_atmo.viewport_and_flags.w > 0.5;
    let lake = draw.sun_color.w > 0.5;
    let dx = dpdx(p.xy) * draw.water_opt.w;
    let dy = dpdy(p.xy) * draw.water_opt.w;
    let pixel = water_footprint(dx, dy);
    let footprint = max(mix(sqrt(pixel.major * pixel.minor), pixel.major, 0.42), 0.1);
    let depth_width = fwidth(in.clip.z);
    var profile = local_shore(p, in.shore_dist_m, lake);
    let shore = profile.distance_m;
    let shore_width = fwidth(shore);
    // Finish all quad derivatives before a lane can exit. Even transparent
    // draped water writes corrected depth. Cutout water overwrites RGB.
    if (behind_cabin(in.clip)) { discard; }
    let depth = surface_depth(in, lake, sky, depth_width);
    let radius = length(p.xy) / max(draw.surface.x, 1.0);
    let detail = (1.0 - smoothstep(0.52, 0.88, radius)) * (1.0 - smoothstep(17000.0, 38000.0, length(p)));
    if (blended && detail <= 0.0) { return WaterOut(vec4<f32>(0.0), depth); }
    let v = normalize(-p);
    let sun = normalize(draw.sun.xyz);
    let wind = min(surface_wind(p.xy, draw.weather.x), 60.0);
    var sea = sea_state(p, v, shore, footprint, pixel, wind, lake);
    var bottom = 0.0;
    var surf = Surf();
    var sandbar = 0.0;
    // Quay cranes and ships can be as bright as exposed sand.
    // Suppress the optical return before classifying a shelf inside a
    // mapped port. The swell still fades with fetch and distance to shore.
    let natural = 1.0 - smoothstep(0.0, 0.65, profile.port);
    if (sky && natural > 0.0) {
        bottom = seabed_return(in, sea.normal, footprint) * natural;
        if (!lake) {
            let coast = waterline_shelf(in.clip, shore, footprint) * natural;
            profile.beach = max(profile.beach, coast.x);
            sandbar = coast.y;
        }
    }
    if (sky && !lake) {
        surf = shoaling(p, profile, bottom, wind, footprint);
        sea.normal = normalize(sea.normal - vec3<f32>(surf.slope, 0.0));
    }
    let nv = clamp(dot(sea.normal, v), 0.0, 1.0);
    let grazing = max(nv, 0.65 * sea.roughness);
    let fresnel = 0.0204 + 0.9796 * pow(1.0 - grazing, 5.0);
    let env = reflected_light(p, v, sea, sun, sky);
    var shadow = 1.0 - draw.weather.z * 0.72;
    if (sky) {
        let normal = normalize(vec3<f32>(p.xy * draw.surface.y, 1.0));
        let uv = in.clip.xy / vec2<f32>(textureDimensions(terrain_depth_tex));
        let nearby = local_visibility(p, sun);
        shadow = field_shadow(p, sun) * terrain_visibility(nearby, p, normal, sun, uv);
    }
    let direct = draw.sun_color.rgb * shadow;
    let daylight = max(draw.sun.w, 0.0);
    let sun_weight = 0.23 + 0.74 * sqrt(max(sun.z, 0.0));
    let focus = focusing(sea.curvature, sun, bottom, footprint) * select(0.48, 0.10, lake);
    let illuminance = vec3<f32>(0.15, 0.25, 0.38) * daylight + direct * sun_weight * (1.0 + focus)
        + vec3<f32>(0.01, 0.015, 0.035) * draw.moon.w;
    let pale_sand = 0.44 * smoothstep(0.0, 0.55, sandbar);
    var body = water_body(p, max(bottom, pale_sand), profile, sea, footprint, lake) * illuminance;
    body += vec3<f32>(0.078, 0.23, 0.19) * illuminance * surf.bubbles;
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
    let reef = smoothstep(0.70, 1.03, bottom) * (1.0 - smoothstep(1.22, 1.68, bottom))
        * select(1.0, 0.0, lake);
    let comb = smoothstep(0.26, 0.92, sea.texture + sea.crest * 0.74);
    let spray = mix(0.98, 0.34, smoothstep(0.8, 9.0, footprint));
    let wash = reef * spray * (0.05 + 0.72 * comb) * (0.48 + 0.52 * smoothstep(0.0, 14.0, wind));
    let toe = sandbar_swash(p, sandbar, bottom, wind);
    let foam = min(sea.foam + wash + surf.foam + toe, 1.0);
    let froth = white * (1.0 + (surf.light - 1.0) * surf.foam);
    color = mix(color, froth, foam);
    if (sky) {
        let trans = aerial_transmittance(length(p), -v, u_atmo.observer_and_time.x, p);
        color = color * trans + ground_scattering(-v, sun, shadow, trans);
    } else {
        let haze = 1.0 - exp(-length(p) * max(draw.sky_horizon.w, 1.0 / 36000.0));
        color = mix(color, draw.sky_horizon.rgb, haze);
    }
    // Mapped high water and the tide in the photograph can differ by
    // metres. Let the draped beach show through the first shallow swells.
    let shallows = smoothstep(0.075, 0.28, bottom);
    let tidal = mix(5.0, 20.0, shallows) * (1.0 - profile.port) * (1.0 - smoothstep(0.6, 6.0, footprint));
    let fade_width = clamp(1.4 + 0.6 * shore_width, 1.4, 5.5) + select(tidal, 0.0, lake);
    let wet = 0.01 + 0.032 * comb + 0.24 * surf.foam;
    let wet_edge = max(surf.wash, smoothstep(0.1, 0.95, surf.foam) * smoothstep(0.1, 1.7, shore));
    let cover = max(smoothstep(0.0, fade_width, shore), wet_edge);
    var coverage = mix(1.0, wet, dry);
    if (lake) { coverage = inland_cover(p, shore, footprint, sky); }
    let alpha = detail * max(toe, cover * coverage);
    return WaterOut(vec4<f32>(encode_output(gentle_shoulder(max(color, vec3<f32>(0.0)))), alpha),
        depth);
}
