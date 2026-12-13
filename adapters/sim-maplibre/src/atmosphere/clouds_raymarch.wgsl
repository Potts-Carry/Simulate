// Multi-layer volumetric clouds (3D Perlin-Worley + Worley erosion, 4-octave multi-scattering,
// dual-lobe Henyey-Greenstein silver linings, storm lightning, high-altitude cirrus) at reduced resolution.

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

fn ray_shell(r_cur: f32, rd_z: f32, r_planet: f32, alt_m: f32) -> vec2<f32> {
    let b = r_cur * rd_z;
    let h_cur = r_cur - r_planet;
    let c = (h_cur - alt_m) * (2.0 * r_planet + h_cur + alt_m);
    let d = b * b - c;
    if (d < 0.0) {
        return vec2<f32>(-1.0, -1.0);
    }
    let s = sqrt(d);
    return vec2<f32>(-b - s, -b + s);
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

// Range of the first visible intersection with a spherical cloud layer.
// Factoring the difference of squares in ray_shell keeps low ceilings stable.
fn shell_range(rd_z: f32, base: f32, top: f32) -> vec2<f32> {
    let alt = u_atmo.observer_and_time.x;
    let radius = u_atmo.observer_and_time.y;
    let upper = ray_shell(radius + alt, rd_z, radius, top);
    if (upper.y < 0.0) { return vec2<f32>(1e9, -1.0); }
    let lower = ray_shell(radius + alt, rd_z, radius, base);
    if (alt < base) {
        return vec2<f32>(max(0.0, lower.y), upper.y);
    }
    return vec2<f32>(max(upper.x, 0.0), select(upper.y, lower.x, lower.x > 0.0));
}

// Four decks, one cyclone and two cells. Keeping disjoint intervals
// separate stops a distant anvil from starving the near deck of samples.
struct CloudPath {
    ranges: array<vec2<f32>, 7>,
    count: u32,
};

fn add_range(path: ptr<function, CloudPath>, span: vec2<f32>, limit: f32) {
    let s = vec2<f32>(span.x, min(span.y, limit));
    if (s.x >= s.y) { return; }
    var i = (*path).count;
    while (i > 0u) {
        let prev = (*path).ranges[i - 1u];
        if (prev.x <= s.x) { break; }
        (*path).ranges[i] = prev;
        i -= 1u;
    }
    (*path).ranges[i] = s;
    (*path).count += 1u;
}

// Intersect the infinite line with a vertical cylinder before clipping
// against the forward height interval. If the observer is inside and
// looking away, the closest point lies behind it but the exit is ahead.
fn cylinder_range(dir: vec2<f32>, center: vec2<f32>, radius: f32) -> vec2<f32> {
    let horizontal_sq = dot(dir, dir);
    let miss = vec2<f32>(1e9, -1.0);
    if (horizontal_sq < 1e-6) {
        return select(miss, vec2<f32>(-1e9, 1e9), dot(center, center) <= radius * radius);
    }
    let t = dot(center, dir) / horizontal_sq;
    let delta = center - dir * t;
    let chord_sq = radius * radius - dot(delta, delta);
    if (chord_sq <= 0.0) { return miss; }
    let range = sqrt(chord_sq / horizontal_sq);
    return vec2<f32>(t - range, t + range);
}

fn intersect_range(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(max(a.x, b.x), min(a.y, b.y));
}

fn volume_range(rd: vec3<f32>, t_end: f32) -> CloudPath {
    var path: CloudPath;
    for (var i = 0u; i < u32(u_atmo.field.east.w); i++) {
        let layer = u_atmo.field.decks[i];
        let s = shell_range(rd.z, layer.y, layer.z);
        add_range(&path, s, t_end);
    }
    let storm = u_atmo.field.vortex;
    if (storm.x > 0.0) {
        let eye = u_atmo.field.cyclone;
        let outer = cylinder_range(rd.xy, eye.xy, eye.w);
        var s = intersect_range(shell_range(rd.z, storm.w, storm.x), outer);
        // Skip clear air only if the actual shell entry falls inside the
        // eye. An earlier wall along a line through the centre stays visible.
        let clear = cylinder_range(rd.xy, eye.xy, CLEAR_EYE * eye.z);
        if (clear.x <= s.x) { s.x = max(s.x, clear.y); }
        if (s.x < s.y) { add_range(&path, s, t_end); }
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        let cylinder = cylinder_range(rd.xy, cell.position.xy, cell.radii.y * 2.0);
        let s = intersect_range(shell_range(rd.z, 0.0, cell.position.w), cylinder);
        if (s.x < s.y) { add_range(&path, s, t_end); }
    }
    return path;
}

fn erode(q: vec3<f32>, h: f32, distance: f32) -> f32 {
    let time = u_atmo.observer_and_time.z;
    let eddy = vec3<f32>(0.35, -0.27, 0.7) * time;
    let a = textureSampleLevel(detail_3d, repeat_sampler, (q + eddy) / 1024.0, 0.0);
    let near = 1.0 - smoothstep(4500.0, 23000.0, distance);
    var shape = 0.27 * (a.r - 0.48) + 0.19 * (a.g - 0.48) + 0.10 * (a.b - 0.48);
    if (near > 0.0) {
        let curl = (a.gba - vec3<f32>(0.47)) * 82.0;
        let b = textureSampleLevel(detail_3d, repeat_sampler, (q.zxy + curl - eddy.yzx) / 256.0, 0.0);
        shape += near * (0.19 * (b.r - 0.48) + 0.13 * (b.g - 0.48) + 0.073 * (b.a - 0.5));
        if (near > 0.5 && u_atmo.cam_vel_and_quality.w > 0.5) {
            let c = textureSampleLevel(detail_3d, repeat_sampler, (q.yzx + b.gba * 18.0 + eddy) / 64.0, 0.0);
            let fade = smoothstep(0.5, 0.68, near);
            shape += near * fade * (0.115 * (c.r - 0.48) + 0.064 * (c.a - 0.5));
        }
    }
    return shape * mix(0.69, 1.0, smoothstep(0.02, 0.24, h));
}

// Extinction per metre, relative height, internal light and storm fraction.
fn volume_sample(p: vec3<f32>, distance: f32, detail: f32) -> vec4<f32> {
    let z = cloud_height(p);
    var volume = vec4<f32>(0.0);
    for (var i = 0u; i < u32(u_atmo.field.east.w); i++) {
        let layer = u_atmo.field.decks[i];
        if (z < layer.y || z > layer.z) { continue; }
        let h = (z - layer.y) / (layer.z - layer.y);
        let q = deck_coordinate(p, layer, h);
        let deck = deck_shape(q, p, layer, h);
        var shape = deck.x;
        if (shape < -0.22) { continue; }
        if (detail > 0.0 && shape < 0.41) { shape += detail * erode(q, h, distance); }
        let edge = smoothstep(0.0, 0.055, deck.y) * (1.0 - smoothstep(0.92, 1.0, deck.y));
        let density = smoothstep(-0.005, 0.196, shape) * edge;
        let sigma = mix(0.025, 0.030, smoothstep(0.62, 0.95, layer.x));
        if (density * sigma > volume.x) {
            volume = vec4<f32>(density * sigma, h, 0.0, select(0.0, 0.60, layer.w > 1.5));
        }
    }
    if (u_atmo.field.vortex.x > 0.0) {
        let wall = cyclone_shape(p, z);
        var shape = wall.x;
        if (detail > 0.0 && shape > -0.23) { shape += detail * erode(cloud_world(p), wall.y, distance); }
        let sigma = 0.008 * smoothstep(-0.05, 0.25, shape) * u_atmo.field.vortex.y;
        if (sigma > volume.x) {
            volume = vec4<f32>(sigma, wall.y, 0.0, 1.0);
        }
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        let tower = tower_shape(p, z, cell);
        var shape = tower.x;
        if (detail > 0.0 && shape > -0.23) { shape += detail * erode(cloud_world(p), tower.y, distance); }
        let shaft = max(tower.y, 0.0);
        var thickness = 0.009;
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
        let sigma = thickness * smoothstep(-0.05, 0.20, shape);
        if (sigma > volume.x) {
            let flash = cell.radii.w * exp(-16.0 * (shaft - 0.34) * (shaft - 0.34));
            volume = vec4<f32>(sigma, shaft, flash, 1.0);
        }
    }
    return volume;
}

// Rotate the existing spatial/temporal seed independently in each dimension.
// A phase is always a fraction of the current stratum, never a distance offset.
fn sample_phase(seed: f32, index: u32, stride: f32) -> f32 {
    return fract(seed + f32(index) * stride);
}

fn light_detail(near: bool, distance: f32) -> f32 {
    if (!near) { return 0.0; }
    return 1.0 - smoothstep(10500.0, 13000.0, distance);
}

fn light_depth(p: vec3<f32>, sun: vec3<f32>, distance: f32, jitter: f32) -> f32 {
    var tau = 0.0;
    var t = 0.0;
    let high = u_atmo.cam_vel_and_quality.w > 0.5;
    let near = high && distance < 13000.0;
    // Resolve the first few tens of metres of self-shadow on sunlit lobes
    // while still reaching the far side of a thick cloud.
    // Converge to the six far samples in a single march. The last interval
    // and the extra near-field erosion both vanish before the count drops.
    let detail = light_detail(near, distance);
    var dt = mix(36.0, 20.0, detail);
    let count = select(4u, select(6u, 7u, near), high);
    for (var i = 0u; i < count; i++) {
        if (i == 6u) { dt *= detail; }
        let phase = sample_phase(jitter, i, 0.5698403);
        let s = t + dt * (0.33 + 0.31 * phase);
        let sample = volume_sample(p + sun * s, distance, select(0.0, detail, i < 3u));
        tau += sample.x * dt;
        if (tau >= 18.0) { break; }
        t += dt;
        dt *= select(2.85, 2.13, high);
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
    let bounce = mix(vec3<f32>(0.080, 0.151, 0.34), vec3<f32>(0.038, 0.080, 0.190), low);
    let horizon = mix(vec3<f32>(0.41, 0.60, 0.92), vec3<f32>(0.77, 0.53, 0.43), low * smoothstep(-0.5, 0.96, mu));
    let mist = mist_weight();
    let air = mix(horizon * (0.54 * day + 0.012), airlight(rd, sun, 1.0), 0.28 + 0.72 * mist);
    let phase = 0.5 + 0.30 * phase_lobe(mu, 0.61) + 0.19 * phase_lobe(mu, -0.32)
        + 0.065 * min(40.0, phase_lobe(mu, 0.90));
    let haze = clamp(u_atmo.weather_params.z * mix(0.52, 1.0, mist), 0.000027, 0.0016);
    // Deep in a cloud, multiply scattered daylight is nearly neutral.
    // The sky-facing hemisphere still receives more light than the ground.
    let skylight = 0.58 + 0.73 * smoothstep(-0.85, 0.87, rd.z) + 0.23 * mu;
    let interior = (vec3<f32>(0.110, 0.133, 0.178) + direct * 0.073) * skylight * day;
    return Illumination(sun, direct, bounce, interior, air, phase, day, haze);
}

fn cloud_radiance(light: Illumination, tau: f32, m: vec4<f32>, p: vec3<f32>, distance: f32) -> vec4<f32> {
    let h = m.y;
    let storm = m.w * (1.0 - smoothstep(0.38, 0.94, h));
    let energy = 1.0 - 0.54 * storm;
    // Suppress the leading edge of very thin samples, while retaining
    // the forward-scattered rim when looking towards the sun.
    let powder = 1.0 - exp(-m.x * 123.0);
    let rim = smoothstep(1.1, 5.0, light.phase);
    let single = 1.78 * exp(-1.86 * tau) * light.phase * mix(0.18 + 0.92 * powder, 1.0, rim);
    let direct = light.direct * (single + 0.27 * exp(-tau * 0.71) + 0.086 * exp(-tau * 0.24));
    // Ambient light penetrates more deeply than the direct beam. Thick
    // pockets are lit mostly by the sky above them.
    var sky_access = 0.50 + 0.50 * exp(-tau * 0.21);
    // On the dark side of a nearby billow a short upward probe resolves
    // skylight in recesses hidden from the direct sun. Fade it out with
    // distance as the relief becomes smaller than the ray spacing.
    let falloff = mix(1.0, 3.8, m.w);
    let occlusion = smoothstep(1.0, 3.0, tau) * (1.0 - smoothstep(4600.0, 11000.0, distance / falloff));
    if (u_atmo.cam_vel_and_quality.w > 0.5 && occlusion > 0.0) {
        let overhead = volume_sample(p + vec3<f32>(0.0, 0.0, 78.0 * falloff), distance, 1.0).x;
        let diffuse = exp(-105.0 * falloff * overhead);
        sky_access *= mix(1.0, 0.58 + (0.91 + 1.25 * m.w) * diffuse, occlusion);
    }
    let up = (0.33 + 1.17 * h + 0.44 * storm) * sky_access;
    var ambient = light.bounce * up * light.daylight;
    let inside = smoothstep(5.0, 14.0, tau) * (1.0 - smoothstep(95.0, 650.0, distance));
    if (inside > 0.0) {
        // The bulk extinction saturates inside dense cores. Resolve the last
        // few tens of metres of diffuse light through wind-advected wisps.
        let q = cloud_world(p - vec3<f32>(transport_en() * u_atmo.observer_and_time.z, 0.0));
        let wisp = textureSampleLevel(detail_3d, repeat_sampler, q / 512.0, 0.0);
        let fill = dot(wisp.rgb - vec3<f32>(0.48), vec3<f32>(1.04, 0.52, 0.28));
        let access = (0.52 + 0.94 * h) * clamp(1.0 - fill, 0.48, 1.58);
        ambient = mix(ambient, light.interior * access, inside);
    }
    let diffuse = ambient + vec3<f32>(0.004, 0.007, 0.015) * (1.0 + 2.0 * u_atmo.moon_dir_and_vis.w);
    let flash = m.z + 0.5 * u_atmo.wind_and_post.z;
    let source = (direct + diffuse) * energy;
    // Only the segment inside the lower atmosphere contributes appreciable
    // haze. From the stratosphere cloud tops should stay sharply illuminated.
    let alt = u_atmo.observer_and_time.x;
    let column = min(1.0, 7600.0 / max(alt, 1.0));
    let fade = exp(-light.haze * distance * column * (1.0 - 0.38 * smoothstep(2400.0, 7800.0, alt)));
    // Beyond the visibility range, cloud, water and terrain converge on
    // the same airlight. A dark shelf must not silhouette through dense rain.
    let clear = 1.0 - smoothstep(0.00032, MIST_EXTINCTION, light.haze);
    let air = light.air * (1.0 - 0.51 * storm * clear);
    return vec4<f32>(mix(air, source, fade), flash * fade);
}

// Opacity-weighted distance in metres is the depth of the radiance
// we actually accumulated, even for a broken deck over foreground terrain.
struct CloudRay {
    color: vec4<f32>,
    distance_m: f32,
    flash: f32,
};

// Very thin, wind-stretched ice filaments integrated separately. A high layer
// must not increase the step length through small cumulus at low altitude.
fn cirrus(rd: vec3<f32>, end: f32, light: Illumination) -> CloudRay {
    let clear = CloudRay(vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
    if (u_atmo.weather_params.x <= 0.0) { return clear; }
    let range = shell_range(rd.z, u_atmo.field.state.z, u_atmo.field.state.w);
    if (range.x > end || range.y <= range.x) { return clear; }
    let t = mix(range.x, min(range.y, end), 0.45);
    let q = cloud_world(rd * t - vec3<f32>(transport_en() * u_atmo.observer_and_time.z * 2.1, 0.0));
    // Integral lattice transforms preserve continuity across origin wraps.
    // Low frequency wind shear bows the fine ice threads without creating a
    // second ridged ceiling at the horizon.
    let broad = cloud_noise(q / 32768.0);
    let warp = cloud_noise(q.zxy / 16384.0);
    let uvw = vec3<f32>(q.x + q.z, q.y - q.x + q.z, q.z - q.y) / 65536.0;
    let bend = (broad.r - 0.32) * 0.125 + (warp.r - 0.32) * 0.041;
    let streak = vec3<f32>(uvw.x * 2.0, uvw.y * 6.0 + bend, uvw.z);
    let wisps = cloud_noise(streak);
    let shear = streak + vec3<f32>(0.0, 0.022 * (wisps.b - 0.48), 0.0);
    let thread = textureSampleLevel(detail_3d, repeat_sampler, shear * vec3<f32>(2.0, 8.0, 1.0), 0.0);
    let density = 0.41 * broad.r + 0.29 * wisps.r + 0.09 * wisps.g + 0.12 * thread.r + 0.09 * thread.a;
    let cov = u_atmo.weather_params.x;
    let weight = smoothstep(0.41 - cov * 0.14, 0.71 - cov * 0.14, density);
    let path = smoothstep(0.0, 450.0, min(range.y, end) - range.x);
    let alpha = 0.19 * path * weight * cov * (1.0 - smoothstep(19000.0, 62000.0, t));
    let source = light.air + light.direct * (0.53 + 0.10 * min(light.phase, 4.0));
    return CloudRay(vec4<f32>(source * alpha, 1.0 - alpha), t, 0.0);
}

fn step_fraction(u: f32, bias: f32, cubic: f32) -> f32 {
    // At full strength the curved term is u²(2-u). Both endpoints
    // and the initial slope stay fixed as this blends in.
    return mix(u, u * u * (1.0 + cubic * (1.0 - u)), bias);
}

fn march(rd: vec3<f32>, span: vec2<f32>, jitter: f32, light: Illumination, ice: CloudRay) -> CloudRay {
    let length_m = span.y - span.x;
    let high = u_atmo.cam_vel_and_quality.w > 0.5;
    let count = u32(clamp(35.0 + sqrt(length_m * 0.060), 32.0, 96.0) * select(0.56, 1.0, high));
    // Ray intervals starting in a cloud can run nearly to the horizon.
    // Keep the first sample within one extinction length of the observer.
    let long_span = smoothstep(2000.0, 22000.0, length_m);
    let stretch = mix(0.33, 0.91, long_span);
    let near = 1.0 - smoothstep(75.0, 750.0, span.x);
    let bias = max(stretch, near * (1.0 - 14.0 * f32(count) / length_m));
    // Far, long intervals trade some entry concentration for a unit exit
    // slope. The quadratic distribution stays intact at a close entry.
    let cubic = smoothstep(750.0, 3000.0, span.x) * long_span;
    var t = span.x;
    var trans = 1.0;
    var radiance = vec3<f32>(0.0);
    var moment = 0.0;
    var flash = 0.0;
    var ice_pending = ice.color.a < 1.0;
    for (var i = 0u; i < count; i++) {
        let u = f32(i + 1u) / f32(count);
        let next_t = span.x + length_m * step_fraction(u, bias, cubic);
        let phase = sample_phase(jitter, i, 0.75487767);
        let dist = mix(t, next_t, phase);
        // Composite ice in distance order, including when the eye starts
        // inside the anvil and a cirrus layer intersects the same interval.
        if (ice_pending && ice.distance_m < dist) {
            moment += trans * (1.0 - ice.color.a) * ice.distance_m;
            radiance += trans * ice.color.rgb;
            trans *= ice.color.a;
            ice_pending = false;
        }
        let p = rd * dist;
        let m = volume_sample(p, dist, 1.0);
        if (m.x > 0.000002) {
            let tau = light_depth(p, light.sun, dist, fract(jitter + f32(i) * 0.381966));
            let source = cloud_radiance(light, tau, m, p, dist);
            let segment = exp(-m.x * (next_t - t));
            let weight = trans * (1.0 - segment);
            moment += weight * dist;
            radiance += weight * source.rgb;
            flash += weight * source.a;
            trans *= segment;
            if (trans < 0.008) {
                // The remaining light is negligible except for the solar
                // disc, which would shine through an otherwise opaque core.
                trans = 0.0;
                break;
            }
        }
        t = next_t;
    }
    if (ice_pending) {
        moment += trans * (1.0 - ice.color.a) * ice.distance_m;
        radiance += trans * ice.color.rgb;
        trans *= ice.color.a;
    }
    return CloudRay(vec4<f32>(radiance, trans), moment / max(1.0 - trans, 1e-5), flash);
}

fn cloud_occluder(uv: vec2<f32>) -> f32 {
    let dt = textureSampleLevel(terrain_depth_tex, depth_sampler, uv, 0.0).r;
    let ds = textureSampleLevel(scene_depth_tex, depth_sampler, uv, 0.0).r;
    return max(dt, ds);
}

fn trace_clouds(in: FullscreenOut) -> CloudRay {
    let clear = CloudRay(vec4<f32>(0.0, 0.0, 0.0, 1.0), 0.0, 0.0);
    let rd = normalize(world_from_uv_depth(in.uv, 1.0));
    let depth = cloud_occluder(in.uv);
    var end = max(155000.0, u_atmo.observer_and_time.x * 1.5);
    if (depth > 0.0) {
        end = min(end, length(world_from_uv_depth(in.uv, depth)));
        if (end < 6.0) { return clear; }
    }
    let light = lighting(rd);
    let ice = cirrus(rd, end, light);
    let horizon = max(92000.0, u_atmo.observer_and_time.x * 1.45);
    var path = volume_range(rd, min(end, horizon));
    if (path.count == 0u) { return ice; }
    let ign = fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715))));
    let jitter = fract(ign + u_atmo.field.origin.w * 0.61803399);
    var integral = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    var moment = 0.0;
    var flash = 0.0;
    var cirrus_layer = ice;
    var i = 0u;
    while (i < path.count) {
        let seed = sample_phase(jitter, i, 0.438579);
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
        let part = march(rd, span, seed, light, layer);
        moment += integral.a * (1.0 - part.color.a) * part.distance_m;
        flash += integral.a * part.flash;
        integral = vec4<f32>(integral.rgb + integral.a * part.color.rgb, integral.a * part.color.a);
        if (integral.a < 0.008) { break; }
    }
    return CloudRay(integral, moment / max(1.0 - integral.a, 1e-5), flash);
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
        let split = cloud_split(px.y);
        let extra = px.x >= split;
        let parity = cloud_parity(px.y) ^ i32(extra);
        let x = 2 * (px.x - select(0, split, extra)) + parity;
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
