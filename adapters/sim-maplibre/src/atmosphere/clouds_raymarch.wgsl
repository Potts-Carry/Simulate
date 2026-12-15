// Multi-layer volumetric clouds (3D Perlin-Worley + Worley erosion, 4-octave multi-scattering,
// dual-lobe Henyey-Greenstein silver linings, storm lightning, high-altitude cirrus) at reduced resolution.

const SINGLE_DECK: bool = SINGLE_KIND >= 0.0;

// SINGLE_DECK lets the compiler inline each view, light and refinement
// probe for a single deck. Both shell intervals, cirrus and the full
// sampling budget remain active. Storms always use the general path.

@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var terrain_depth_tex: texture_2d<f32>;
@group(0) @binding(2) var scene_depth_tex: texture_2d<f32>;
@group(0) @binding(3) var transmittance_lut: texture_2d<f32>;
@group(0) @binding(4) var skyview_lut: texture_2d<f32>;
@group(0) @binding(5) var weather_2d: texture_2d<f32>;
@group(0) @binding(6) var base_3d: texture_3d<f32>;
@group(0) @binding(7) var detail_3d: texture_3d<f32>;
@group(0) @binding(8) var clamp_sampler: sampler;
@group(0) @binding(9) var repeat_sampler: sampler;
@group(0) @binding(10) var skyview_sampler: sampler;
@group(0) @binding(11) var depth_sampler: sampler;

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

// A sample stands for a segment of the viewing or lighting ray. Fade out
// wavelengths the segment cannot resolve before applying the density ramp.
// The projected footprint also grows when the atmosphere target shrinks.
fn sample_width(step_m: f32, distance_m: f32) -> f32 {
    let texel = 2.0 * length(u_atmo.inv_clip_from_anchor_enu[1].xyz)
        / max(1.0, f32(u_atmo.field.sampling.y));
    // Close to the eye, depth undersampling dominates. Further out, keep
    // transverse detail that is still resolved across neighbouring rays.
    let pixel = distance_m * texel;
    let ratio = mix(0.36, 0.26, smoothstep(500.0, 3500.0, distance_m));
    return max(pixel, step_m * ratio);
}

// Detail volumes have 4, 8 and 14 cells per period. The coarse field
// sculpts the silhouette. The finer fields only fray a resolved boundary.
fn erode(q: vec3<f32>, h: f32, width: f32) -> f32 {
    if (width >= 235.0) { return 0.0; }
    let eddy = vec3<f32>(0.35, -0.27, 0.7) * u_atmo.observer_and_time.z;
    let a = textureSampleLevel(detail_3d, repeat_sampler, (q + eddy) / 1024.0, 0.0);
    let bands = vec3<f32>(1.0) - smoothstep(
        vec3<f32>(48.0, 27.0, 12.0), vec3<f32>(235.0, 122.0, 64.0), vec3<f32>(width));
    var shape = dot((a.rgb - vec3<f32>(0.48)) * bands, vec3<f32>(0.305, 0.188, 0.120));
    if (width < 62.0) {
        let curl = (a.gba - vec3<f32>(0.47)) * 74.0;
        let b = textureSampleLevel(detail_3d, repeat_sampler, (q.zxy + curl - eddy.yzx) / 256.0, 0.0);
        let coarse = 1.0 - smoothstep(10.0, 62.0, width);
        let fine = 1.0 - smoothstep(5.0, 28.0, width);
        shape += coarse * 0.200 * (b.r - 0.48)
            + fine * (0.086 * (b.g - 0.48) + 0.058 * (b.a - 0.5));
        if (width < 14.0 && u_atmo.cam_vel_and_quality.w > 0.5) {
            let c = textureSampleLevel(detail_3d, repeat_sampler, (q.yzx + b.gba * 8.0 + eddy) / 64.0, 0.0);
            shape += (1.0 - smoothstep(2.5, 14.0, width)) * (0.102 * (c.r - 0.48) + 0.054 * (c.a - 0.5));
        }
    }
    return shape * mix(0.62, 1.0, smoothstep(0.02, 0.24, h));
}

// Extinction per metre, relative height, internal light and storm fraction.
fn volume_sample(p: vec3<f32>, width: f32, detail: f32) -> vec4<f32> {
    return sample_column(p, width, detail, 0.0).material;
}

struct CloudProbe {
    material: vec4<f32>,
    support: f32,
};

// The midpoint of a grazing step can miss the cloud while its ends
// are inside. Test a wider boundary for subdivision only. Never integrate
// that padding as density, including while refinement is fading in.
fn sample_column(p: vec3<f32>, width: f32, detail: f32, pad: f32) -> CloudProbe {
    let z = cloud_height(p);
    // Within a few mean free paths a single tuft can cover the whole
    // view between frames. Integrate those wisps over a wider footprint
    // as we enter them, keeping the distant silhouette intact.
    let immersion = 1.0 - smoothstep(25.0, 115.0, length(p));
    let local_width = max(width, 52.0 * immersion);
    var support = 0.0;
    var volume = vec4<f32>(0.0);
    for (var i = 0u; i < select(u32(u_atmo.field.east.w), 1u, SINGLE_DECK); i++) {
        let d = u_atmo.field.decks[i];
        let layer = vec4<f32>(d.xyz, select(d.w, SINGLE_KIND, SINGLE_DECK));
        if (z < layer.y || z > layer.z) { continue; }
        let h = (z - layer.y) / (layer.z - layer.y);
        let q = deck_coordinate(p, layer, h);
        let deck = deck_shape(q, p, layer, h, local_width);
        var shape = deck.x;
        let margin_start = select(-0.18, -0.092, layer.w > 0.5);
        if (shape + pad < margin_start) { continue; }
        if (detail > 0.0 && shape > margin_start && shape < 0.41) {
            let enter = select(smoothstep(-0.18, -0.035, shape),
                smoothstep(-0.092, 0.06, shape), layer.w > 0.5);
            let margin = enter * (1.0 - smoothstep(0.28, 0.41, shape));
            let strength = select(1.0, mix(0.56, 0.23, smoothstep(0.68, 0.97, layer.x)), layer.w < 0.5);
            shape += strength * margin * detail * erode(q, h, local_width);
        }
        let band = density_band(width, layer.w > 0.5) + vec2<f32>(-0.025, 0.025) * immersion;
        let sigma = deck_extinction(u_atmo.field.extinction[i], h, vec2<f32>(shape, deck.y), band);
        support = max(support, refinement_support(shape, band.x, pad));
        if (sigma > volume.x) {
            volume = vec4<f32>(sigma, h, 0.0, select(0.0, 0.60, layer.w > 1.5));
        }
    }
    if (SINGLE_DECK) { return CloudProbe(volume, support); }
    if (u_atmo.field.vortex.x > 0.0) {
        let low = eye_cloud_sample(p, z, width, pad);
        support = max(support, low.z);
        if (low.x > volume.x) { volume = vec4<f32>(low.xy, 0.0, 0.0); }
        let wall = cyclone_shape(p, z);
        var shape = wall.x;
        if (detail > 0.0 && shape > -0.23) {
            let margin = smoothstep(-0.23, -0.07, shape);
            let strength = mix(0.91, 0.34, smoothstep(0.6, 0.88, wall.y));
            shape += strength * margin * detail * erode(cloud_world(p), wall.y, width);
        }
        let sigma = 0.013 * smoothstep(-0.023, 0.163, shape) * u_atmo.field.vortex.y;
        if (sigma > volume.x) {
            volume = vec4<f32>(sigma, wall.y, 0.0, 1.0);
        }
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        let tower = tower_shape(p, z, cell);
        var shape = tower.x;
        if (detail > 0.0 && shape > -0.18) {
            // Small turrets give way to a smoother glaciated cap.
            let strength = (1.0 - smoothstep(0.59, 0.86, tower.y) * 0.76)
                * smoothstep(-0.18, 0.0, shape);
            shape += strength * detail * erode(cloud_world(p), tower.y, width);
        }
        let shaft = max(tower.y, 0.0);
        var thickness = mix(0.022, 0.006, smoothstep(0.59, 0.90, tower.y));
        if (tower.y < 0.026 && shape > -0.05) {
            // Wind-sheared fallstreaks. Stagger their descent and thin
            // their lower ends over the ground to avoid a solid cylinder.
            let streak = p.xy - cell.position.xy + cell.flow.zw * min(0.0, z - cell.position.z) * 0.072;
            let filaments = cloud_noise(vec3<f32>(streak, z * 0.11) / 4096.0);
            let veil = smoothstep(0.55, 0.91, filaments.g + 0.38 * filaments.r);
            let falloff = 0.49 + 0.51 * smoothstep(0.0, cell.position.z * 0.8, z);
            let rain = (0.00015 + 0.00074 * veil) * cell.radii.z * falloff;
            thickness = mix(rain, thickness, smoothstep(-0.005, 0.026, tower.y));
        }
        let sigma = thickness * smoothstep(-0.05, 0.20, shape) * (1.0 - smoothstep(0.96, 1.0, shaft));
        if (sigma > volume.x) {
            let flash = cell.radii.w * exp(-16.0 * (shaft - 0.34) * (shaft - 0.34));
            volume = vec4<f32>(sigma, shaft, flash, 1.0);
        }
    }
    return CloudProbe(volume, support);
}

fn light_depth(p: vec3<f32>, sun: vec3<f32>, distance: f32, width: f32, jitter: f32) -> f32 {
    var tau = 0.0;
    var t = 0.0;
    let high = u_atmo.cam_vel_and_quality.w > 0.5;
    let near = high && distance < 13000.0;
    let gap = sun_gap(p, sun);
    // Resolve the first few tens of metres of self-shadow on sunlit lobes
    // while still reaching the far side of a thick cloud.
    // Converge to the six far samples in a single march. The last interval
    // and the extra near-field erosion both vanish before the count drops.
    let detail = light_detail(near, distance);
    var dt = mix(36.0, 16.0, detail);
    let count = select(4u, select(6u, 7u, near), high);
    let spread = mix(0.03, 0.10, smoothstep(100.0, 700.0, distance));
    for (var i = 0u; i < count; i++) {
        if (i == 6u) { dt *= detail; }
        let phase = sample_phase(jitter, i, 0.5698403);
        let along = t + dt * (0.485 + spread * (phase - 0.5));
        let s = along + select(0.0, gap.y, along >= gap.x);
        let cone = max(width * 0.95, dt * 0.48);
        let sample = volume_sample(p + sun * s, cone, select(0.0, detail, i < 4u));
        let depth = sample.x * dt;
        // Far shadow samples subtend a cone. A single dense hit in a
        // large interval must not switch off the whole direct lobe.
        let unresolved = smoothstep(60.0, 390.0, dt);
        tau += depth / (1.0 + 0.28 * unresolved * depth);
        if (tau >= 18.0) { break; }
        t += dt;
        dt *= select(2.85, 2.19, high);
    }
    return tau;
}

fn phase_lobe(mu: f32, g: f32) -> f32 {
    let denom = max(1.0 + g*g - 2.0 * g * mu, 0.001);
    return (1.0 - g*g) * inverseSqrt(denom * denom * denom);
}

struct Illumination {
    sun: vec3<f32>,
    direct: vec3<f32>,
    bounce: vec3<f32>,
    interior: vec3<f32>,
    air: vec3<f32>,
    far_air: vec3<f32>,
    phase: f32,
    daylight: f32,
    haze: f32,
};

fn lighting(rd: vec3<f32>) -> Illumination {
    let sun = normalize(u_atmo.sun_dir_and_vis.xyz);
    let mu = dot(rd, sun);
    let height = max(1.4, u_atmo.observer_and_time.x * 0.001);
    let rg = u_atmo.observer_and_time.y * 0.001;
    let solar = sample_transmittance(rg + min(height, 12.0), max(sun.z, 0.018), rg);
    let day = smoothstep(-0.125, 0.14, sun.z) * u_atmo.sun_dir_and_vis.w;
    let low = 1.0 - smoothstep(0.01, 0.38, sun.z);
    let power = smoothstep(-0.06, 0.055, sun.z) * u_atmo.sun_dir_and_vis.w;
    let tint = mix(vec3<f32>(1.0), vec3<f32>(1.40, 0.87, 0.66), low);
    let direct = solar * tint * power;
    let bounce = mix(vec3<f32>(0.106, 0.165, 0.306), vec3<f32>(0.048, 0.077, 0.172), low);
    let horizon = mix(vec3<f32>(0.41, 0.60, 0.92), vec3<f32>(0.77, 0.53, 0.43), low * smoothstep(-0.5, 0.96, mu));
    let mist = mist_weight();
    let far_air = airlight(rd, sun, 1.0);
    let air = mix(horizon * (0.54 * day + 0.012), far_air, 0.28 + 0.72 * mist);
    let phase = 0.5 + 0.30 * phase_lobe(mu, 0.61) + 0.19 * phase_lobe(mu, -0.32)
        + 0.065 * min(40.0, phase_lobe(mu, 0.90));
    let haze = cloud_haze(mist);
    // Deep in a cloud, multiply scattered daylight is nearly neutral.
    // The sky-facing hemisphere still receives more light than the ground.
    let skylight = 0.70 + 0.52 * smoothstep(-0.85, 0.87, rd.z) + 0.18 * mu;
    let interior = (vec3<f32>(0.129, 0.146, 0.176) + direct * 0.115) * skylight * day;
    return Illumination(sun, direct, bounce, interior, air, far_air, phase, day, haze);
}

// Only the lower atmosphere contributes appreciable haze to the
// sightline from a high-altitude observer.
fn haze_column() -> f32 {
    let alt = u_atmo.observer_and_time.x;
    return min(1.0, 7600.0 / max(alt, 1.0)) * (1.0 - 0.38 * smoothstep(2400.0, 7800.0, alt));
}

fn cloud_radiance(light: Illumination, tau: f32, m: vec4<f32>, p: vec3<f32>, distance: f32) -> vec4<f32> {
    let h = m.y;
    let storm = m.w * (1.0 - smoothstep(0.38, 0.94, h));
    let eye = u_atmo.field.cyclone;
    // The solar march resolves local shadows. The far side of a deep
    // eyewall lies beyond that march, so project the beam through the
    // upper opening and approximate the light returned by its lit side.
    var wall_light = 0.0;
    var open_sky = 1.0;
    var inner = 0.0;
    if (!SINGLE_DECK && u_atmo.field.vortex.x > 0.0 && cloud_height(p) < u_atmo.field.vortex.x) {
        let spot = (p.xy - eye.xy) / eye.z;
        let x = length(spot);
        let storm_top = u_atmo.field.vortex.x;
        let height = cloud_height(p);
        inner = (1.0 - smoothstep(0.93, 1.32, x)) * smoothstep(0.0, 0.18, u_atmo.field.vortex.y);
        let aperture = spot + light.sun.xy * (max(0.0, 0.86 * storm_top - height)
            / (max(0.08, light.sun.z) * eye.z));
        let visible = 1.0 - smoothstep(0.76, 1.23, length(aperture));
        let shoulder = 0.45 + 0.58 * smoothstep(0.1, 0.94, h);
        let shade = mix(0.54, 1.0, m.w);
        open_sky = mix(1.0, shade * mix(0.05, 1.0, visible), inner);
        let facing = dot(spot, light.sun.xy) / max(x, 0.01);
        let sunlit = smoothstep(-0.02, 0.68, 0.55 * h * light.sun.z - facing);
        let crown = smoothstep(0.72, 0.94, h) * smoothstep(0.0, 0.42, light.sun.z);
        wall_light = m.w * inner * (shoulder * (0.20 + 1.76 * sunlit) + 1.05 * crown);
    }
    let energy = 1.0 - 0.63 * storm * (1.0 - inner);
    // Suppress the leading edge of very thin samples, while retaining
    // the forward-scattered rim when looking towards the sun.
    let powder = 1.0 - exp(-m.x * 90.0);
    let rim = smoothstep(1.1, 5.0, light.phase);
    // At close range a single shadow probe can dominate the view.
    // Ease towards diffuse illumination in the last few extinction lengths.
    let local = 1.0 - smoothstep(40.0, 185.0, distance);
    let single = (1.97 - 0.62 * local) * exp(-1.74 * tau)
        * light.phase * mix(0.33 + 0.85 * powder, 1.0, rim);
    let direct = light.direct * (single + 0.37 * exp(-tau * 0.71) + 0.106 * exp(-tau * 0.20));
    // Ambient light penetrates more deeply than the direct beam. Thick
    // pockets are lit mostly by the sky above them.
    let top_light = 0.40 + 0.09 * local;
    var sky_access = mix(top_light, 1.0, exp(-tau * 0.28));
    // On the dark side of a nearby billow a short upward probe resolves
    // skylight in recesses hidden from the direct sun. Fade it out with
    // distance as the relief becomes smaller than the ray spacing.
    let falloff = mix(1.0, 3.8, m.w);
    let occlusion = smoothstep(0.80, 2.34, tau) * (1.0 - 0.6 * local)
        * (1.0 - smoothstep(4600.0, 11000.0, distance / falloff));
    if (u_atmo.cam_vel_and_quality.w > 0.5 && occlusion > 0.0) {
        let overhead = volume_sample(p + vec3<f32>(0.0, 0.0, 50.0 * falloff), max(11.0, distance * 0.003), 1.0).x;
        let diffuse = exp(-105.0 * falloff * overhead);
        sky_access *= mix(1.0, 0.47 + (1.27 + 0.98 * m.w) * diffuse, occlusion);
    }
    let up = (0.45 + 1.12 * h + 0.35 * storm) * sky_access;
    var ambient = light.bounce * up * light.daylight;
    let inside = smoothstep(1.5, 8.0, tau) * (1.0 - smoothstep(90.0, 520.0, distance));
    if (inside > 0.0) {
        // The bulk extinction saturates inside dense cores. Resolve the last
        // few tens of metres of diffuse light through wind-advected wisps.
        let q = cloud_world(p - vec3<f32>(transport_en() * u_atmo.observer_and_time.z, 0.0));
        let wisp = textureSampleLevel(detail_3d, repeat_sampler, q / 1024.0, 0.0);
        let fill = dot(wisp.rgb - vec3<f32>(0.48), vec3<f32>(0.52, 0.22, 0.06));
        let access = (0.67 + 0.81 * h) * clamp(1.0 - fill, 0.77, 1.23);
        ambient = mix(ambient, light.interior * access, inside);
    }
    let diffuse = ambient + vec3<f32>(0.004, 0.007, 0.015) * (1.0 + 2.0 * u_atmo.moon_dir_and_vis.w);
    let flash = m.z + 0.5 * u_atmo.wind_and_post.z;
    let reflected = light.daylight * wall_light * (0.62 + 0.78 * sky_access) *
        (light.direct * vec3<f32>(0.198, 0.211, 0.223) + light.bounce * 0.15);
    let eye_sky = mix(1.0, 0.94 + 0.06 * m.w, inner);
    let source = (direct * open_sky + diffuse * eye_sky) * energy + reflected;
    let fade = exp(-light.haze * distance * haze_column());
    // Beyond the visibility range, cloud, water and terrain converge on
    // the same airlight. A dark shelf must not silhouette through dense rain.
    let clear = 1.0 - smoothstep(0.00032, MIST_EXTINCTION, light.haze);
    let near_air = mix(light.air, vec3<f32>(0.40, 0.52, 0.68) * light.daylight, 0.54 * inner * clear) *
        (1.0 - 0.60 * storm * clear * (1.0 - 0.67 * inner));
    // Fade the local tint over the last few optical depths so the far
    // edge of a high deck blends into the sky along this same ray.
    let air = mix(light.far_air, near_air, smoothstep(0.016, 0.24, fade));
    return vec4<f32>(mix(air, source, fade), flash * fade);
}

// The temporal pass needs the distance of the light visible along the ray.
struct CloudRay {
    color: vec4<f32>,
    distance_m: f32,
    flash: f32,
};

// Translation moves a feature on screen in proportion to inverse distance.
// Adding ordinary distances lets a trace of cirrus drag a nearby wisp
// kilometres backwards. Accumulate disparity with the same visibility
// weights as light and convert once, after all intervals are composited.
struct CloudSegment {
    color: vec4<f32>,
    disparity: f32,
    flash: f32,
};

fn cloud_disparity(weight: f32, distance_m: f32) -> f32 {
    // Inside roughly two extinction lengths the light is diffuse. Limit
    // motion here so a single sample at the eye cannot dominate the ray.
    return weight / max(distance_m, 80.0);
}

fn cloud_distance(trans: f32, disparity: f32) -> f32 {
    return (1.0 - trans) / max(disparity, 1e-12);
}

// Fade the last trace of the solar disc continuously at the opacity
// cutoff. Distribute that residual over the visible samples, preserving
// the brightness and the depth of a uniformly lit surface.
fn resolved_cloud(integral: vec4<f32>, disparity: f32, flash: f32) -> CloudRay {
    let depth = cloud_distance(integral.a, disparity);
    if (integral.a >= 0.016) { return CloudRay(integral, depth, flash); }
    let trans = integral.a * smoothstep(0.008, 0.016, integral.a);
    let scale = (1.0 - trans) / (1.0 - integral.a);
    return CloudRay(vec4<f32>(integral.rgb * scale, trans), depth, flash * scale);
}

// Very thin, wind-stretched ice filaments integrated separately. A high layer
// must not increase the step length through small cumulus at low altitude.
fn cirrus(rd: vec3<f32>, end: f32, light: Illumination) -> CloudRay {
    let clear = CloudRay(vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
    if (u_atmo.weather_params.x <= 0.0) { return clear; }
    let range = shell_intervals(rd.z, u_atmo.field.state.z, u_atmo.field.state.w).xy;
    if (range.x > end || range.y <= range.x) { return clear; }
    let t = mix(range.x, min(range.y, end), 0.45);
    let wind = transport_en();
    let q = cloud_world(rd * t - vec3<f32>(wind * u_atmo.observer_and_time.z * 2.1, 0.0));
    // Warp groups of ice crystals at two scales, then resolve short,
    // wind-sheared filaments inside them. The integer lattice is periodic
    // across all three axes of the globe-space origin.
    let front = cloud_noise(q / 32768.0);
    let tuft = cloud_noise(q.zxy / 16384.0);
    let flow = -(u_atmo.field.east.xyz * wind.x + u_atmo.field.north.xyz * wind.y)
        / max(2.0, length(wind));
    let bent = q + 720.0 * (front.gba - vec3<f32>(0.48))
        + 240.0 * (tuft.gba - vec3<f32>(0.48)) + flow * (650.0 * (tuft.r - 0.42));
    let uvw = vec3<f32>(bent.x + bent.z, bent.y - bent.x + bent.z, bent.z - bent.y) / 8192.0;
    let wisp = cloud_noise(uvw * vec3<f32>(1.0, 2.0, 1.0));
    let curl = 0.12 * (wisp.gba - vec3<f32>(0.48));
    let ice = textureSampleLevel(detail_3d, repeat_sampler, uvw * vec3<f32>(4.0, 8.0, 2.0) + curl, 0.0);
    let fine = 0.15 * (ice.r - 0.48) + 0.062 * (ice.a - 0.5);
    let detail = fine * (1.0 - smoothstep(18000.0, 43000.0, t));
    let density = 0.42 * front.r + 0.14 * tuft.r + 0.24 * wisp.r + 0.10 * wisp.g + 0.04 + detail;
    let cov = u_atmo.weather_params.x;
    let weight = smoothstep(0.43 - cov * 0.11, 0.72 - cov * 0.11, density);
    let path = smoothstep(0.0, 450.0, min(range.y, end) - range.x);
    let alpha = 0.146 * path * weight * cov * (1.0 - smoothstep(19000.0, 62000.0, t));
    let source = light.air + light.direct * (0.53 + 0.10 * min(light.phase, 4.0));
    return CloudRay(vec4<f32>(source * alpha, 1.0 - alpha), t, 0.0);
}

struct OpticalStep {
    material: vec4<f32>,
    distance_m: f32,
    opacity: f32,
    width_m: f32,
};

const REFINE_START: f32 = 1.7;

// A long grazing step can swallow an entire sunlit rim. Resolve only
// this interval, even if the preceding midpoint missed the cloud.
// Shade the optical centroid once after accumulating its sub-steps.
fn optical_step(rd: vec3<f32>, width: f32, dist: f32, start_m: f32, span: f32,
                probe: CloudProbe, optical_depth: f32) -> OpticalStep {
    let coarse = probe.material;
    let opacity = 1.0 - exp(-coarse.x * span);
    // The deep eyewall and convective cells have their own profiles.
    if (optical_depth <= REFINE_START || coarse.w > 0.95) {
        return OpticalStep(coarse, dist, opacity, width);
    }
    let limit = select(6u, 10u, u_atmo.cam_vel_and_quality.w > 0.5);
    // Resolve the near face with about three samples per step. Grow the
    // last interval continuously instead of rescaling all previous ones.
    let stride = max(clamp(span / 3.0, 10.0, 63.0), span / f32(limit));
    // Only recover finer structure after refinement has taken full
    // effect. Use the same footprint for density and self-shadowing.
    let resolved = min(width, sample_width(stride, dist));
    let footprint = mix(width, resolved, smoothstep(2.7, 4.7, optical_depth));
    var alpha = 0.0;
    var moment = 0.0;
    var material = vec4<f32>(0.0);
    for (var j = 0u; j < limit; j++) {
        let start = f32(j) * stride;
        let dt = min(stride, span - start);
        if (dt < 0.001) { break; }
        let offset = start + 0.5 * dt;
        let sample = volume_sample(rd * (start_m + offset), footprint, 1.0);
        let weight = (1.0 - alpha) * (1.0 - exp(-sample.x * dt));
        alpha += weight;
        material += weight * sample;
        moment += weight * offset;
        if (alpha > 0.992) { break; }
    }
    // Fade in the sub-steps across both the optical and spatial boundaries.
    // Weight the two centroids by their contributions to opacity.
    let support = select(probe.support, 1.0, coarse.x > 0.0);
    let blend = smoothstep(REFINE_START, 2.5, optical_depth) * support;
    let combined = mix(opacity, alpha, blend);
    let inv = 1.0 / max(0.00001, combined);
    let center = mix((dist - start_m) * opacity, moment, blend) * inv;
    return OpticalStep(mix(coarse * opacity, material, blend) * inv, start_m + center, combined, footprint);
}

fn march(rd: vec3<f32>, span: vec2<f32>, jitter: vec2<f32>, light: Illumination, ice: CloudRay) -> CloudSegment {
    let length_m = span.y - span.x;
    let high = u_atmo.cam_vel_and_quality.w > 0.5;
    // A fractional budget grows a short final step continuously instead
    // of moving the entire sampling grid whenever the count changes.
    let budget = min(35.0 + sqrt(length_m * 0.060), 96.0) * select(0.56, 1.0, high);
    let count = u32(ceil(budget));
    let near = 1.0 - smoothstep(75.0, 750.0, span.x);
    let curve = step_curve(span.x, length_m, budget, near);
    let eye = u_atmo.field.cyclone;
    let peaks = u_atmo.field.extinction;
    let peak = max(max(peaks.x, peaks.y), max(peaks.z, peaks.w));
    let haze = light.haze * haze_column();
    // Translate the lattice as a whole. Covering a full step removes the
    // striping on oblique rays without opening random gaps between samples.
    let offset = (jitter.y - 0.5) / budget;
    var t = span.x;
    var trans = 1.0;
    var radiance = vec3<f32>(0.0);
    var disparity = 0.0;
    var flash = 0.0;
    var ice_pending = ice.color.a < 1.0;
    let ice_disparity = cloud_disparity(1.0 - ice.color.a, ice.distance_m);
    for (var i = 0u; i < count; i++) {
        let f = min(f32(i + 1u) / budget, 1.0);
        let u = shifted_boundary(f, budget, offset, t);
        let next_t = mix(span.x, span.y, step_fraction(u, curve));
        // Only a small residual dither within each shifted stratum.
        let phase = 0.5 + 0.06 * (sample_phase(jitter.x, i, 0.75487767) - 0.5);
        let dist = mix(t, next_t, phase);
        // Composite ice in distance order, including when the eye starts
        // inside the anvil and a cirrus layer intersects the same interval.
        if (ice_pending && ice.distance_m < dist) {
            disparity += trans * ice_disparity;
            radiance += trans * ice.color.rgb;
            trans *= ice.color.a;
            ice_pending = false;
        }
        let p = rd * dist;
        let width = sample_width(length_m * step_slope(f, curve) / budget, dist);
        let start_m = t;
        let step_m = next_t - start_m;
        t = next_t;
        // Subdivide where a single step could hide the illuminated
        // face of a dense cloud. Fade the work out behind surface mist.
        let low = u_atmo.field.eye_cloud;
        var low_peak = 0.0;
        if (!SINGLE_DECK && low.x > 0.0) {
            let z = cloud_height(p);
            if (z > low.y && z < low.z && distance(eye.xy, p.xy) < EYE_MIX_END * eye.z) {
                low_peak = low.w * condensate((z - low.y) / (low.z - low.y));
            }
        }
        let optical_depth = step_m * max(peak, low_peak) * (1.0 - smoothstep(0.8, 2.1, haze * dist));
        let pad = select(0.0, 0.05 + 0.10 * smoothstep(5.0, 38.0, optical_depth), optical_depth > REFINE_START);
        let probe = sample_column(p, width, 1.0, pad);
        if (probe.material.x <= 0.000002 && probe.support <= 0.0) { continue; }
        let sample = optical_step(rd, width, dist, start_m, step_m, probe, optical_depth);
        if (sample.opacity <= 0.00001) { continue; }
        let point = rd * sample.distance_m;
        let seed = fract(jitter.x + f32(i) * 0.381966);
        let tau = light_depth(point, light.sun, sample.distance_m, sample.width_m, seed);
        let source = cloud_radiance(light, tau, sample.material, point, sample.distance_m);
        let weight = trans * sample.opacity;
        disparity += cloud_disparity(weight, sample.distance_m);
        radiance += weight * source.rgb;
        flash += weight * source.a;
        trans -= weight;
        if (trans < 0.008) { break; }
    }
    if (ice_pending) {
        disparity += trans * ice_disparity;
        radiance += trans * ice.color.rgb;
        trans *= ice.color.a;
    }
    return CloudSegment(vec4<f32>(radiance, trans), disparity, flash);
}

fn cloud_occluder(uv: vec2<f32>) -> f32 {
    let dt = textureSampleLevel(terrain_depth_tex, depth_sampler, uv, 0.0).r;
    let ds = textureSampleLevel(scene_depth_tex, depth_sampler, uv, 0.0).r;
    return max(dt, ds);
}

fn trace_clouds(in: FullscreenOut) -> CloudRay {
    let clear = CloudRay(vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
    // A negative depth marks a foreground occluder. A clear stochastic
    // sample has zero depth and can still use history from nearby wisps.
    let blocked = CloudRay(clear.color, -1.0, 0.0);
    let rd = normalize(world_from_uv_depth(in.uv, 1.0));
    let depth = cloud_occluder(in.uv);
    var end = max(155000.0, u_atmo.observer_and_time.x * 1.5);
    if (depth > 0.0) {
        end = min(end, length(world_from_uv_depth(in.uv, depth)));
        if (end < 6.0) { return blocked; }
    }
    let light = lighting(rd);
    let ice = cirrus(rd, end, light);
    let horizon = max(92000.0, u_atmo.observer_and_time.x * 1.45);
    var path = volume_range(rd, min(end, horizon));
    if (path.count == 0u) {
        if (depth > 0.0 && ice.color.a >= 1.0) { return blocked; }
        return ice;
    }
    let interleaved = u_atmo.field.sampling.w != 0u;
    let rotation = pixel_shift(vec2<u32>(in.clip.xy), interleaved);
    let turn = select(0.41421356, 0.0, interleaved);
    let jitter = fract(rotation + u_atmo.field.origin.w * vec2<f32>(0.61803399, turn));
    var integral = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    var disparity = 0.0;
    var flash = 0.0;
    var cirrus_layer = ice;
    var i = 0u;
    while (i < path.count) {
        let seed = sample_phase(jitter.x, i, 0.438579);
        var span = path.ranges[i];
        i += 1u;
        // Merge overlapping volumes. Optical density already combines all
        // contributors at a sample, so each metre must be integrated once.
        while (i < path.count && path.ranges[i].x <= span.y) {
            span.y = max(span.y, path.ranges[i].y);
            i += 1u;
        }
        let with_ice = i == path.count || cirrus_layer.distance_m <= span.y;
        var layer = clear;
        if (with_ice) { layer = cirrus_layer; cirrus_layer = clear; }
        let part = march(rd, span, vec2<f32>(seed, jitter.y), light, layer);
        disparity += integral.a * part.disparity;
        flash += integral.a * part.flash;
        integral = vec4<f32>(integral.rgb + integral.a * part.color.rgb, integral.a * part.color.a);
        if (integral.a < 0.008) { break; }
    }
    return resolved_cloud(integral, disparity, flash);
}

// A flash lasts only a few frames. Store its integrated light alongside
// the cloud depth so the history contains only persistent illumination.
struct CloudOutput {
    @location(0) color: vec4<f32>,
    @location(1) depth_flash: vec2<f32>,
};

// Only interpolate where the four neighbours see the same surface. March
// both parities along mountains, buildings and airframe silhouettes.
fn crosses_edge(uv: vec2<f32>, dims: vec2<f32>) -> bool {
    let dx = vec2<f32>(1.0 / dims.x, 0.0);
    let dy = vec2<f32>(0.0, 1.0 / dims.y);
    let depth = cloud_occluder(uv);
    let a = cloud_occluder(uv - dx);
    let b = cloud_occluder(uv + dx);
    let c = cloud_occluder(uv - dy);
    let d = cloud_occluder(uv + dy);
    let nearest = max(depth, max(max(a, b), max(c, d)));
    let farthest = min(depth, min(min(a, b), min(c, d)));
    return nearest * 0.75 > farthest;
}

@fragment
fn fs_main(in: FullscreenOut) -> CloudOutput {
    var pixel = in;
    if (u_atmo.field.sampling.w != 0u) {
        let dims = vec2<f32>(u_atmo.field.sampling.xy);
        let px = vec2<i32>(in.clip.xy);
        let row = cloud_row(px.y);
        let extra = px.x >= row.split;
        let x = screen_column(px.x, row);
        pixel.clip.x = f32(x) + 0.5;
        pixel.uv = pixel.clip.xy / dims;
        if (extra && !crosses_edge(pixel.uv, dims)) {
            // Transmittance is non-negative for every integrated sample.
            return CloudOutput(vec4<f32>(-1.0), vec2<f32>(0.0));
        }
    }
    let ray = trace_clouds(pixel);
    let distance_km = min(65504.0, ray.distance_m * 0.001);
    return CloudOutput(ray.color, vec2<f32>(distance_km, ray.flash));
}
