// HDR scene combine: linearizes scene, bilateral-upsamples volumetric clouds,
// adds screen-space crepuscular god rays and wind-slanted rain/snow precipitation streaks.

@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var scene_color_tex: texture_2d<f32>;
@group(0) @binding(2) var clouds_tex: texture_2d<f32>;
@group(0) @binding(3) var terrain_depth_tex: texture_2d<f32>;
@group(0) @binding(4) var scene_depth_tex: texture_2d<f32>;
@group(0) @binding(5) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(6) var clamp_sampler: sampler;
@group(0) @binding(7) var depth_sampler: sampler;
@group(0) @binding(8) var scene_pre_water: texture_2d<f32>;
@group(0) @binding(9) var weather_2d: texture_2d<f32>;
@group(0) @binding(10) var base_3d: texture_3d<f32>;
@group(0) @binding(11) var repeat_sampler: sampler;
@group(0) @binding(12) var cloud_depth_flash: texture_2d<f32>;
@group(0) @binding(13) var cumulus_volume: texture_3d<f32>;
@group(0) @binding(14) var cumulus_table: texture_2d_array<u32>;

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

const ATMO_HEIGHT_KM: f32 = 100.0;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    if (TARGET_ENCODES) {
        return max(c, vec3<f32>(0.0));
    }
    let lo = c / 12.92;
    let hi = pow(max((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(0.0)), vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn world_from_uv_depth(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let h = u_atmo.inv_clip_from_anchor_enu * vec4<f32>(ndc, depth, 1.0);
    return h.xyz / max(abs(h.w), 1e-6) * sign(h.w);
}

fn sample_transmittance(r_km: f32, mu: f32, rg_km: f32) -> vec3<f32> {
    let r_top = rg_km + ATMO_HEIGHT_KM;
    let h = sqrt(max(r_top * r_top - rg_km * rg_km, 1e-4));
    let rho = sqrt(max(r_km * r_km - rg_km * rg_km, 0.0));
    let disc = max(r_km * r_km * (mu * mu - 1.0) + r_top * r_top, 0.0);
    let d = max(-r_km * mu + sqrt(disc), 0.0);
    let d_min = r_top - r_km;
    let d_max = rho + h;
    let uv = vec2<f32>(
        clamp((d - d_min) / max(d_max - d_min, 1e-4), 0.0, 1.0),
        clamp(rho / h, 0.0, 1.0),
    );
    return textureSampleLevel(transmittance_lut, clamp_sampler, uv, 0.0).rgb;
}

// Load one low-res cloud texel without filtering foreground hole sentinels.
fn lit_cloud_texel(coord: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    let c = clamp(coord, vec2<i32>(0), dims - vec2<i32>(1));
    let clouds = textureLoad(clouds_tex, c, 0);
    if (clouds.a > 1.0) { return clouds; }
    let local = max(u_atmo.field.cells[0].radii.w, u_atmo.field.cells[1].radii.w);
    if (max(local, u_atmo.wind_and_post.z) <= 0.0) { return clouds; }
    let at = (vec2<f32>(c) + 0.5) / vec2<f32>(dims);
    let flash = textureSampleLevel(cloud_depth_flash, clamp_sampler, at, 0.0).g;
    return clouds + flash * vec4<f32>(0.74, 0.78, 1.0, 0.0);
}

// A tile arriving at the horizon changes its depth even through a
// completely opaque cloud. Keep the spatial reconstruction from the
// same valid unblocked taps so the hidden horizon cannot redraw a line in the sky.
struct CloudFootprint {
    spatial: vec4<f32>,
    spatial_weight: f32,
    bilateral: vec4<f32>,
    depth_weight: f32,
    max_transmittance: f32,
};

fn add_cloud_tap(taps: ptr<function, CloudFootprint>, light: vec4<f32>, area: f32, error: f32) {
    // Skip foreground hole sentinels (`a > 1.0`) so thin cockpit struts never
    // inject fake clear-sky blue halos into neighbouring cloud pixels.
    if (light.a > 1.0) { return; }
    let weight = area * (1.0 - smoothstep(0.06, 0.45, error));
    (*taps).spatial += light * area;
    (*taps).spatial_weight += area;
    (*taps).bilateral += light * weight;
    (*taps).depth_weight += weight;
    (*taps).max_transmittance = max((*taps).max_transmittance, light.a);
}

fn resolve_cloud_taps(taps: CloudFootprint) -> vec4<f32> {
    let visible = cloud_edge_weight(taps.max_transmittance);
    let spatial = taps.spatial / max(taps.spatial_weight, 1e-5);
    return mix(spatial, taps.bilateral / max(taps.depth_weight, 1e-5), visible);
}

fn bilateral_clouds(uv: vec2<f32>, d_full: f32) -> vec4<f32> {
    let dims_u = textureDimensions(clouds_tex);
    let dims = vec2<f32>(dims_u);
    let dims_i = vec2<i32>(dims_u);
    let grid = uv * dims - vec2<f32>(0.5);
    let base = floor(grid);
    let base_i = vec2<i32>(base);
    let f = fract(grid);
    var taps: CloudFootprint;
    // Bilinear reconstruction with a relative reversed-Z edge test. Adjacent
    // sky and terrain samples must never bleed over the cockpit silhouette.
    for (var y = 0; y <= 1; y++) {
        for (var x = 0; x <= 1; x++) {
            let offset = vec2<f32>(f32(x), f32(y));
            let coord = base_i + vec2<i32>(x, y);
            let suv = (base + offset + vec2<f32>(0.5)) / dims;
            let ds = textureSampleLevel(scene_depth_tex, depth_sampler, suv, 0.0).r;
            let dt = textureSampleLevel(terrain_depth_tex, depth_sampler, suv, 0.0).r;
            let dn = max(ds, dt);
            let error = abs(d_full - dn) / max(max(d_full, dn), 1e-8);
            let spatial = vec2<f32>(1.0) - abs(offset - f);
            add_cloud_tap(&taps, lit_cloud_texel(coord, dims_i), spatial.x * spatial.y, error);
        }
    }
    if (taps.depth_weight < 0.001) {
        if (d_full > 0.0 && length(world_from_uv_depth(uv, d_full)) < 150.0) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        // Ring-2 fallback: gather unblocked surrounding low-res texels around thin struts/sights.
        var ring_sum = vec4<f32>(0.0);
        var ring_w = 0.0;
        for (var oy = -1; oy <= 2; oy++) {
            for (var ox = -1; ox <= 2; ox++) {
                let sample = lit_cloud_texel(base_i + vec2<i32>(ox, oy), dims_i);
                if (sample.a <= 1.0) {
                    let delta = vec2<f32>(f32(ox), f32(oy)) - f;
                    let w = 1.0 / (0.25 + dot(delta, delta));
                    ring_sum += sample * w;
                    ring_w += w;
                }
            }
        }
        if (ring_w > 0.0) {
            return ring_sum / ring_w;
        }
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return resolve_cloud_taps(taps);
}

fn crepuscular_god_rays(uv: vec2<f32>, rd: vec3<f32>, sun_dir: vec3<f32>, sun_tr: vec3<f32>) -> vec3<f32> {
    let sun_vis = u_atmo.sun_dir_and_vis.w * smoothstep(-0.04, 0.08, sun_dir.z);
    let cos_sun = dot(rd, sun_dir);
    if (sun_vis <= 0.01 || cos_sun <= 0.15) {
        return vec3<f32>(0.0);
    }
    let overcast_block = (1.0 - smoothstep(0.72, 0.92, u_atmo.cloud_params.x))
        * (1.0 - in_cloud_factor(u_atmo.observer_and_time.x));
    if (overcast_block <= 0.0) {
        return vec3<f32>(0.0);
    }
    let clip = u_atmo.curr_clip_from_enu * vec4<f32>(sun_dir * 120000.0, 1.0);
    if (clip.w <= 0.1) {
        return vec3<f32>(0.0);
    }
    let ndc = clip.xy / clip.w;
    let sun_uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (any(sun_uv < vec2<f32>(-0.45)) || any(sun_uv > vec2<f32>(1.45))) {
        return vec3<f32>(0.0);
    }
    let px = uv * u_atmo.viewport_and_flags.xy;
    let jitter = fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
    let delta = (sun_uv - uv) * 0.85;
    let steps = 16u;
    var shafts = 0.0;
    var decay = 1.0;
    let has_clouds = u_atmo.field.up.w > 0.5;

    for (var i = 0u; i < steps; i++) {
        let t = (f32(i) + jitter) / f32(steps);
        let suv = uv + delta * t;
        if (all(suv >= vec2<f32>(0.0)) && all(suv <= vec2<f32>(1.0))) {
            let dt = textureSampleLevel(terrain_depth_tex, depth_sampler, suv, 0.0).r;
            let depth = max(dt, textureSampleLevel(scene_depth_tex, depth_sampler, suv, 0.0).r);
            var cloud_tr = 1.0;
            if (has_clouds) {
                let tr = textureSampleLevel(clouds_tex, clamp_sampler, suv, 0.0).a;
                cloud_tr = select(tr, 0.0, tr > 1.0);
            }
            let sky_open = select(0.0, 1.0, depth <= 0.0);
            shafts += sky_open * cloud_tr * decay;
        }
        decay *= 0.90;
    }
    let radial = pow(clamp(cos_sun, 0.0, 1.0), 6.0);
    let mist_boost = 0.14 + 0.24 * u_atmo.weather_params.y + 0.28 * u_atmo.cloud_params.x;
    return sun_tr * (shafts / f32(steps)) * radial * sun_vis * mist_boost * overcast_block;
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + vec2<f32>(dot(q, q + vec2<f32>(45.32)));
    return fract(r.x * r.y);
}

fn precipitation_overlay(uv: vec2<f32>, d_scene: f32, sun_tr: vec3<f32>) -> vec3<f32> {
    let precip = u_atmo.weather_params.w;
    if (precip <= 0.01 || u_atmo.field.state.y > 0.5) {
        return vec3<f32>(0.0);
    }
    // Keep rain/snow outside near cockpit interior surfaces (< ~1.4 m).
    if (d_scene > 0.18) {
        return vec3<f32>(0.0);
    }
    let is_snow = u_atmo.viewport_and_flags.z > 0.5;
    let time_s = u_atmo.observer_and_time.z;
    let wind_slant = clamp(-sin(u_atmo.wind_and_post.y) * u_atmo.wind_and_post.x * 0.035, -0.55, 0.55);
    let aspect = u_atmo.viewport_and_flags.x / max(u_atmo.viewport_and_flags.y, 1.0);
    var acc = 0.0;

    for (var layer = 0u; layer < 4u; layer++) {
        let lf = f32(layer);
        let scale = select(vec2<f32>((44.0 + 16.0 * lf) * aspect, 5.8 + 1.4 * lf), vec2<f32>(22.0 * aspect, 18.0), is_snow) * (1.0 + 0.25 * lf);
        let speed = select(5.0 + 1.5 * lf, 0.55 + 0.18 * lf, is_snow);
        var p = vec2<f32>(uv.x + uv.y * wind_slant, uv.y) * scale;
        p.x += lf * 3.17;
        p.y -= time_s * speed;
        if (is_snow) {
            p.x += sin(time_s * 1.8 + uv.y * 9.0 + lf) * 0.35;
        }
        let cell = floor(p);
        let f = fract(p);
        let rnd = hash21(cell + vec2<f32>(lf * 29.3, 7.1));
        let threshold = 1.0 - precip * (0.30 - 0.045 * lf);
        if (rnd > threshold) {
            let cx = 0.18 + 0.64 * fract(rnd * 37.0);
            let cy = 0.12 + 0.76 * fract(rnd * 91.0);
            let d = vec2<f32>((f.x - cx) * select(7.5, 2.8, is_snow), (f.y - cy) * select(1.05, 2.2, is_snow));
            let streak = smoothstep(0.38, 0.0, length(d));
            let depth_fade = 0.35 + 0.65 * fract(rnd * 13.7);
            acc += streak * (0.42 - 0.07 * lf) * depth_fade;
        }
    }
    let daylight = clamp(u_atmo.observer_and_time.w, 0.08, 1.0);
    let below_base = 1.0 - smoothstep(u_atmo.cloud_params.y - 25.0, u_atmo.cloud_params.y + 95.0, u_atmo.observer_and_time.x);
    let tint = mix(vec3<f32>(0.36, 0.42, 0.52), sun_tr * 0.45 + vec3<f32>(0.24), daylight);
    return tint * acc * precip * below_base * select(0.28, 0.36, is_snow);
}

fn exact_coord(clip_xy: vec2<f32>, dims: vec2<u32>) -> vec2<i32> {
    return clamp(
        vec2<i32>(clip_xy),
        vec2<i32>(0),
        vec2<i32>(dims) - vec2<i32>(1),
    );
}

// The foreground draw already has diffuse light from the CPU sky dome.
// Resolve the local loss of direct light from a passing cloud, including
// objects in front of clear sky. Leave the near cockpit, luminous pixels
// and the terrain and water shaded by the previous passes alone.
fn foreground_shadow(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let d = length(p);
    if (d < 3.0 || d > 520.0 || abs(cloud_height(p)) < 2.0) { return color; }
    let sun = u_atmo.sun_dir_and_vis.xyz;
    let beam = smoothstep(0.0, 0.13, sun.z) * u_atmo.sun_dir_and_vis.w;
    let fade = smoothstep(3.0, 8.0, d) * (1.0 - smoothstep(220.0, 520.0, d));
    let lit = 1.0 - smoothstep(0.56, 1.0, max(color.r, max(color.g, color.b)));
    let loss = (1.0 - field_shadow(p, sun)) * beam * fade * lit;
    return color * (vec3<f32>(1.0) - loss * vec3<f32>(0.56, 0.48, 0.36));
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    return combine(in);
}

// The dial pass uses transparent black for the yoke and other occluders.
// Leave partially covered MSAA boundary pixels in the original image.
// Negative HDR alpha marks the dial pixels for the matching tonemap pass.
@fragment
fn fs_dials(in: FullscreenOut) -> @location(0) vec4<f32> {
    if (textureLoad(scene_color_tex, vec2<i32>(in.clip.xy), 0).a < 0.999) {
        discard;
    }
    return vec4<f32>(combine(in).rgb, -1.0);
}

fn storm_bolt(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let glow = max(u_atmo.field.cells[0].radii.w, u_atmo.field.cells[1].radii.w);
    if (glow <= 0.0) { return vec3<f32>(0.0); }
    let rd = normalize(world_from_uv_depth(uv, 0.0));
    let step = vec2<f32>(0.0, 1.0 / max(u_atmo.viewport_and_flags.y, 1.0));
    let pixel = max(distance(rd, normalize(world_from_uv_depth(uv + step, 0.0))), 1e-6);
    let limit = select(1e9, length(world_from_uv_depth(uv, max(depth, 1e-9))), depth > 0.0);
    return bolt_light(rd, pixel, limit) * vec3<f32>(0.78, 0.84, 1.0);
}

// The blit compressed the highlights of the ground. Undo that where the blit is still visible,
// also through a shadow laid over it: a shadow only scales the blit, so its rim would show as a
// bright outline if it lost the restored light.
fn ground_light(linear: vec3<f32>, pre_water: vec3<f32>, foreground: bool) -> vec3<f32> {
    let lum = dot(linear, vec3<f32>(0.2126, 0.7152, 0.0722));
    let downstream_hdr = linear * (1.0 + 0.55 * smoothstep(0.75, 1.0, lum));
    if (foreground) { return downstream_hdr; }
    let pre_blit = pre_water / (vec3<f32>(1.0) + max(pre_water - vec3<f32>(0.85), vec3<f32>(0.0)) * 0.45);
    let blit = clamp(pre_blit, vec3<f32>(0.0), vec3<f32>(1.0));
    let shade = clamp(dot(linear, blit) / max(dot(blit, blit), 1e-8), 0.0, 1.0);
    let shaded = blit * shade;
    // Scale the colour tolerance by local luminance so dark night cockpits
    // never match dark night terrain behind them.
    let ref_lum = max(
        max(shaded.r, max(shaded.g, shaded.b)),
        max(linear.r, max(linear.g, linear.b)),
    );
    let tol = clamp(ref_lum * 0.12, 0.0005, 0.006);
    let untouched = 1.0 - smoothstep(tol, tol * 3.0, length(linear - shaded));
    return mix(downstream_hdr, pre_water * shade, untouched);
}

// Light from the surface at one pixel and from the cloud in front of it.
fn surface_light(at: vec2<f32>, raw: vec3<f32>, dt: f32, ds: f32) -> vec3<f32> {
    let uv = at / u_atmo.viewport_and_flags.xy;
    let linear = srgb_to_linear(raw);
    let pw_px = exact_coord(at, textureDimensions(scene_pre_water));
    let pre_water = max(textureLoad(scene_pre_water, pw_px, 0).rgb, vec3<f32>(0.0));
    let has_clouds = u_atmo.field.up.w > 0.5;
    // Closer geometry (cockpit, aircraft, 3D tiles) wrote depth over the ground.
    let foreground = ds > dt * 1.001 + 1e-6;
    var color = ground_light(linear, pre_water, foreground);
    let d_full = max(dt, ds);

    if (has_clouds && ds > 1.2 * dt) {
        color = foreground_shadow(color, world_from_uv_depth(uv, ds));
    }
    let veil = cloud_share(surface_distance(uv, d_full));
    if (has_clouds && veil > 0.0) {
        let clouds = bilateral_clouds(uv, d_full);
        let seen = (color + storm_bolt(uv, d_full)) * clouds.a + clouds.rgb;
        color = mix(color, seen, veil);
    }
    return color;
}

fn surface_distance(uv: vec2<f32>, depth: f32) -> f32 {
    return select(1e9, length(world_from_uv_depth(uv, max(depth, 1e-9))), depth > 0.0);
}

// How much of the cloud in front of a surface to draw. The ray march leaves out anything
// closer than 6 m, so bring the cloud in over the next few metres instead of at a line.
fn cloud_share(distance: f32) -> f32 {
    return smoothstep(6.0, 14.0, distance);
}

// How far a surface belongs to the cabin around the eye. From outside the aircraft none does,
// however close its skin comes. From inside, the wing and the nose pass gradually to the outside.
fn cabin_share(distance: f32, eye_in_cabin: f32) -> f32 {
    return eye_in_cabin * (1.0 - smoothstep(4.0, 10.0, distance));
}

// Depth of the terrain and of the whole scene at a pixel. y is the share of the pixel that
// the nearest surface covers.
struct PixelDepth {
    terrain: vec2<f32>,
    scene: vec2<f32>,
};

const SIDES: array<vec2<f32>, 4> = array<vec2<f32>, 4>(
    vec2<f32>(1.0, 0.0), vec2<f32>(-1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(0.0, -1.0),
);

fn pixel_depth(at: vec2<f32>) -> PixelDepth {
    let dt = textureLoad(terrain_depth_tex, exact_coord(at, textureDimensions(terrain_depth_tex)), 0).rg;
    let ds = textureLoad(scene_depth_tex, exact_coord(at, textureDimensions(scene_depth_tex)), 0).rg;
    return PixelDepth(dt, ds);
}

// Colours of the near surface and of the rest in a pixel that also shows `behind`.
struct Unmixed {
    near: vec3<f32>,
    rest: vec3<f32>,
};

// A turning rotor or a pane tints a pixel without adding to `share`. What the near surface
// cannot account for stays with the background, so that the two always add up to `mixed`.
fn unmix(mixed: vec3<f32>, behind: vec3<f32>, share: f32) -> Unmixed {
    let near = clamp((mixed - (1.0 - share) * behind) / share, vec3<f32>(0.0), vec3<f32>(1.0));
    let rest = clamp((mixed - share * near) / (1.0 - share), vec3<f32>(0.0), vec3<f32>(1.0));
    return Unmixed(near, rest);
}

// The outline of a wing or a ridge crosses its pixels. Such a pixel holds the depth of the
// near surface only, so the cloud behind it would be missing from the rest of the pixel and
// leave a dark, stepped rim. Take that rest from the neighbour that sees the background.
fn outlined_light(at: vec2<f32>, raw: vec3<f32>, depth: PixelDepth) -> vec3<f32> {
    let dt = depth.terrain.x;
    let ds = depth.scene.x;
    let nearest = max(dt, ds);
    let share = select(depth.terrain.y, depth.scene.y, ds >= dt);
    if (nearest <= 0.0 || share <= 0.0 || share > 0.99) { return surface_light(at, raw, dt, ds); }
    var behind = at;
    var farthest = 0.7 * nearest;
    var found = false;
    for (var i = 0; i < 4; i++) {
        let next = clamp(at + SIDES[i], vec2<f32>(0.5), u_atmo.viewport_and_flags.xy - 0.5);
        let d = pixel_depth(next);
        let reach = max(d.terrain.x, d.scene.x);
        if (reach < farthest) {
            farthest = reach;
            behind = next;
            found = true;
        }
    }
    if (!found) { return surface_light(at, raw, dt, ds); }
    let far = pixel_depth(behind);
    let far_raw = textureLoad(scene_color_tex, exact_coord(behind, textureDimensions(scene_color_tex)), 0).rgb;
    // The terrain pass shaded a ridge as if it filled the pixel. The colour of an aircraft
    // pixel is already a mixture, and its parts must come out again.
    var parts = Unmixed(raw, far_raw);
    if (ds > 1.2 * dt) { parts = unmix(raw, far_raw, share); }
    let background = surface_light(behind, parts.rest, far.terrain.x, far.scene.x);
    return mix(background, surface_light(at, parts.near, dt, ds), share);
}

fn combine(in: FullscreenOut) -> vec4<f32> {
    let c_px = exact_coord(in.clip.xy, textureDimensions(scene_color_tex));
    let raw = textureLoad(scene_color_tex, c_px, 0).rgb;
    if (u_atmo.viewport_and_flags.w < 0.5) {
        return vec4<f32>(srgb_to_linear(raw), 1.0);
    }
    let depth = pixel_depth(in.clip.xy);
    let ds = depth.scene.x;
    var color = outlined_light(in.clip.xy, raw, depth);
    // The ground at the eye's feet is outside too, however near it is.
    let airframe = ds > depth.terrain.x * 1.001 + 1e-6;
    let cabin = cabin_share(surface_distance(in.uv, ds), u_atmo.eye.z);
    let inside = select(0.0, depth.scene.y * cabin, airframe);

    if (u_atmo.viewport_and_flags.w > 0.5) {
        let rd = normalize(world_from_uv_depth(in.uv, 0.0));
        let sun_dir = normalize(u_atmo.sun_dir_and_vis.xyz);
        let rg_km = max(u_atmo.observer_and_time.y * 0.001, 100.0);
        let h_km = max(u_atmo.observer_and_time.x * 0.001, 0.001);
        let sun_tr = sample_transmittance(rg_km + h_km, max(sun_dir.z, 0.01), rg_km);
        color += crepuscular_god_rays(in.uv, rd, sun_dir, sun_tr);
        color += precipitation_overlay(in.uv, ds, sun_tr);
    }

    // The eye adapts to the world outside, not to the cockpit around it.
    return vec4<f32>(max(color, vec3<f32>(0.0)), 1.0 - inside);
}
