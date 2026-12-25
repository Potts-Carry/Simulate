// View-ray integration of condensate, sheared ice and storm lightning.
// The solar and diffuse light paths are defined in clouds_lighting.wgsl.

const SINGLE_DECK: bool = SINGLE_KIND >= 0.0;

// Keep the path solver and every light, view and refinement probe on
// the same set of volumes. Cirrus and low eye clouds remain independent.
fn deck_count() -> u32 {
    return select(select(u32(u_atmo.field.east.w), 1u, SINGLE_DECK), 0u, CYCLONE_ONLY);
}

fn cell_count() -> u32 {
    return select(u32(u_atmo.field.north.w), 0u, CYCLONE_ONLY || SINGLE_DECK);
}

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
// sculpts the silhouette. The finer fields only fray a resolved boundary. Each octave
// is weaker in step with its size, so domes carry smaller domes. A strong fine octave
// digs pits and worms into them instead.
fn erode(q: vec3<f32>, h: f32, width: f32) -> f32 {
    if (width >= 235.0) { return 0.0; }
    let eddy = vec3<f32>(0.35, -0.27, 0.7) * u_atmo.observer_and_time.z;
    let a = textureSampleLevel(detail_3d, repeat_sampler, (q + eddy) / 1024.0, 0.0);
    let bands = vec3<f32>(1.0) - smoothstep(
        vec3<f32>(48.0, 27.0, 12.0), vec3<f32>(235.0, 122.0, 64.0), vec3<f32>(width));
    // Rising parcels bulge. Under the base, sinking damp air hangs in shreds, which are
    // cells turned inside out. Take those from other octaves. The same ones would cancel
    // where the two meet and leave a bare, smooth ribbon just above the base.
    let rise = smoothstep(0.0, 0.07, h);
    let sink = -0.75 * (1.0 - rise);
    let weights = bands * vec3<f32>(0.119, 0.057, 0.032);
    var shape = dot(rise * (a.rgb - vec3<f32>(0.48)) + sink * (a.gbr - vec3<f32>(0.48)), weights);
    // Turrets between the largest of those cells and the smallest of the deck. Without them
    // a cloud seen from a few hundred metres keeps the straight sides of the coarse field.
    // The largest cell is the strongest: a few broad domes carry the smaller ones, where
    // equal shares of every size look like popcorn.
    // The air rises in some places and rests in others, so buds crowd on a part of the face
    // and leave the rest of it calm.
    var vigour = 1.0;
    if (width < 160.0) {
        let turret = cloud_noise((q.yzx + 60.0 * a.gbr) / 2048.0);
        vigour = mix(0.60, 1.35, smoothstep(0.16, 0.56, turret.r));
        shape += (1.0 - smoothstep(30.0, 160.0, width))
            * dot(turret - vec4<f32>(0.42, 0.48, 0.48, 0.48), vec4<f32>(0.147, 0.112, 0.055, 0.015));
    }
    if (width < 62.0) {
        let curl = (a.gba - vec3<f32>(0.47)) * 34.0;
        let b = textureSampleLevel(detail_3d, repeat_sampler, (q.zxy + curl - eddy.yzx) / 256.0, 0.0);
        let coarse = 1.0 - smoothstep(10.0, 62.0, width);
        let fine = 1.0 - smoothstep(5.0, 28.0, width);
        let tufts = rise * (b.rga - vec3<f32>(0.48, 0.48, 0.5)) + sink * (b.gba - vec3<f32>(0.48, 0.48, 0.5));
        shape += vigour * dot(tufts, vec3<f32>(0.062 * coarse, 0.037 * fine, 0.018 * fine));
        if (width < 20.0 && u_atmo.cam_vel_and_quality.w > 0.5) {
            let c = textureSampleLevel(detail_3d, repeat_sampler, (q.yzx + b.gba * 21.0 + eddy) / 128.0, 0.0);
            let frays = rise * (c.rgb - vec3<f32>(0.48)) + sink * (c.gbr - vec3<f32>(0.48));
            shape += vigour * (1.0 - smoothstep(3.7, 20.0, width)) * dot(frays, vec3<f32>(0.026, 0.026, 0.019));
        }
    }
    return shape;
}

// Extinction per metre, relative height, internal light and storm fraction.
fn volume_sample(p: vec3<f32>, width: f32, detail: f32) -> vec4<f32> {
    // Light wanders through the small gaps between the buds of a cumulus and fills them.
    return sample_column(p, width, detail, 0.45, 0.0).material;
}

const CELL_EXTINCTION: f32 = 0.022;

const FRAY: f32 = 0.04;

// A rising top has a firm face. Where the air no longer rises, the edge evaporates and
// fades out over tens of metres. Both kinds meet on one cloud, hundreds of metres apart,
// and most of the firm ones are near the top. Close to the eye the vapour itself is
// resolved, so blur the edge less.
fn fraying(q: vec3<f32>, h: f32, distance: f32) -> f32 {
    let growth = smoothstep(0.26, 0.56, cloud_noise((q.zxy + 311.0) / 4096.0).r + 0.35 * (h - 0.45));
    return FRAY * (1.0 - growth) * mix(0.35, 1.0, smoothstep(300.0, 1500.0, distance));
}

struct CloudProbe {
    material: vec4<f32>,
    support: f32,
    relief: f32, // how far the detail swells the face outwards
};

// The midpoint of a grazing step can miss the cloud while its ends
// are inside. Test a wider boundary for subdivision only. Never integrate
// that padding as density, including while refinement is fading in.
fn sample_column(p: vec3<f32>, width: f32, detail: f32, buds: f32, pad: f32) -> CloudProbe {
    let z = cloud_height(p);
    // Within a few mean free paths a single tuft can cover the whole
    // view between frames. Integrate those wisps over a wider footprint
    // as we enter them, keeping the distant silhouette intact.
    let immersion = 1.0 - smoothstep(12.0, 80.0, length(p));
    let local_width = max(width, 20.0 * immersion);
    var support = 0.0;
    var relief = 0.0;
    var volume = vec4<f32>(0.0);
    for (var i = 0u; i < deck_count(); i++) {
        let d = u_atmo.field.decks[i];
        let layer = vec4<f32>(d.xyz, select(d.w, SINGLE_KIND, SINGLE_DECK));
        if (z < layer.y || z > layer.z) { continue; }
        let h = (z - layer.y) / (layer.z - layer.y);
        let q = deck_coordinate(p, layer, h);
        if (is_cumulus(i)) {
            var parcel = cumulus_parcel(p, q, z - layer.y, h, local_width, detail * buds);
            parcel.band += vec2<f32>(-0.045, 0.045) * immersion;
            let sigma = parcel.water
                * deck_extinction(u_atmo.field.extinction[i], h, vec2<f32>(parcel.shape, h), parcel.band);
            support = max(support, refinement_support(parcel.shape, parcel.band.x, pad));
            if (sigma > volume.x) {
                volume = vec4<f32>(sigma, h, 0.0, 0.0);
                relief = parcel.relief;
            }
            continue;
        }
        let deck = deck_shape(q, p, layer, h, local_width);
        var shape = deck.x;
        var swell = 0.0;
        let margin_start = select(-0.18, -0.20, layer.w > 0.5);
        if (shape + pad < margin_start) { continue; }
        if (detail > 0.0 && shape > margin_start && shape < 0.41) {
            let enter = select(smoothstep(-0.18, -0.035, shape),
                smoothstep(-0.20, -0.09, shape), layer.w > 0.5);
            let margin = enter * (1.0 - smoothstep(0.28, 0.41, shape));
            let strength = select(0.97, mix(0.90, 0.36, smoothstep(0.68, 0.97, layer.x)), layer.w < 0.5);
            swell = strength * margin * detail * erode(q, h, local_width);
            if (layer.w > 0.5 && swell > 0.0) { swell *= smoothstep(-0.17, -0.05, shape); }
            shape += swell;
        }
        var band = density_band(width, layer.w > 0.5) + vec2<f32>(-0.025, 0.025) * immersion;
        if (layer.w > 0.5 && shape > band.x - 0.6 * FRAY && shape < band.y + 1.4 * FRAY) {
            band += vec2<f32>(-0.6, 1.4) * fraying(q, h, length(p));
        }
        let mixing = mixing_fraction(deck.x, layer.w);
        let sigma = mixing * deck_extinction(u_atmo.field.extinction[i], h, vec2<f32>(shape, deck.y), band);
        support = max(support, refinement_support(shape, band.x, pad));
        if (sigma > volume.x) {
            volume = vec4<f32>(sigma, h, 0.0, select(0.0, 0.60, layer.w > 1.5));
            relief = swell;
        }
    }
    if (SINGLE_DECK) { return CloudProbe(volume, support, relief); }
    if (u_atmo.field.vortex.x > 0.0) {
        let low = eye_cloud_sample(p, z, max(width, (1.0 - detail) * 125.0), pad * 0.74);
        support = max(support, low.z);
        if (low.x > volume.x) { volume = vec4<f32>(low.xy, 0.0, 0.0); relief = 0.0; }
        let wall = cyclone_shape(p, z);
        var shape = wall.x;
        if (detail > 0.0 && shape > -0.23) {
            let margin = smoothstep(-0.23, -0.07, shape);
            let strength = mix(1.41, 0.112, smoothstep(0.40, 0.80, wall.y));
            shape += strength * margin * detail * erode(cloud_world(p), wall.y, width);
        }
        support = max(support, refinement_support(shape, -0.023, pad * 0.61));
        let core = eyewall_extinction(wall.y) * smoothstep(-0.023, 0.163, shape);
        let sigma = max(core, ICE_EXTINCTION * wall.z) * u_atmo.field.vortex.y;
        if (sigma > volume.x) {
            volume = vec4<f32>(sigma, wall.y, 0.0, 1.0);
            relief = 0.0;
        }
    }
    for (var i = 0u; i < cell_count(); i++) {
        let cell = u_atmo.field.cells[i];
        let tower = tower_shape(p, z, cell, local_width);
        var shape = tower.x;
        var swell = 0.0;
        if (detail > 0.0 && shape > -0.18 && shape < 0.42) {
            // Small turrets give way to a smoother glaciated cap.
            // A distant tower shows its turrets, not the tufts on them. Tufts near the
            // size of a ray only speckle the shaded side.
            let far = smoothstep(14.0, 62.0, width);
            // The clear air over the ice has a shape of -0.10, and no shreds may form in it.
            let cap = smoothstep(0.59, 0.80, tower.y);
            let strength = 1.15 * (1.0 - 0.25 * far) * (1.0 - 0.60 * cap)
                * smoothstep(mix(-0.18, -0.095, cap), 0.0, shape);
            swell = strength * detail * erode(cloud_world(p), tower.y, width * (1.4 + 0.7 * far));
            shape += swell;
        }
        support = max(support, refinement_support(shape, -0.05, pad));
        let shaft = max(tower.y, 0.0);
        var thickness = mix(CELL_EXTINCTION, 0.006, smoothstep(0.59, 0.90, tower.y));
        if (tower.y < 0.026 && shape > -0.05) {
            // Wind-sheared fallstreaks. Stagger their descent and thin
            // their lower ends over the ground to avoid a solid cylinder.
            let streak = p.xy - cell.position.xy + cell.flow.zw * min(0.0, z - cell.position.z) * 0.072;
            let filaments = cloud_noise(vec3<f32>(streak, z * 0.11) / 4096.0);
            let veil = smoothstep(0.55, 0.91, filaments.g + 0.38 * filaments.r);
            let falloff = 0.49 + 0.51 * smoothstep(0.0, cell.position.z * 0.8, z);
            // Rain is heaviest under the core and thins to nothing at the edge of the shaft.
            // The edge wanders, so the curtain never ends in a straight wall.
            let reach = length(streak) / max(cell.radii.x, 1.0) + 0.55 * (filaments.b - 0.48);
            let curtain = 1.0 - smoothstep(0.18, 1.02, reach);
            let rain = (0.00012 + 0.00082 * veil) * cell.radii.z * falloff * curtain;
            // The simulated towers have a flat base of their own. Noise needs a soft one.
            let foot = select(-0.005, 0.0, has_storm_towers());
            thickness = mix(rain, thickness, smoothstep(foot, 0.026, tower.y));
        }
        // Ice thins out over kilometres, while the towers end in a firm face.
        let dense = mix(0.14, 0.34, smoothstep(0.64, 0.80, tower.y));
        let sigma = thickness * smoothstep(-0.03, dense, shape) * (1.0 - smoothstep(0.96, 1.0, shaft));
        if (sigma > volume.x) {
            let flash = flash_glow(p, z, cell, i);
            volume = vec4<f32>(sigma, shaft, flash, 1.0);
            relief = swell;
        }
    }
    return CloudProbe(volume, support, relief);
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
    relief: f32,
};

const REFINE_START: f32 = 1.7;

// A long grazing step can swallow an entire sunlit rim. Resolve only
// this interval, even if the preceding midpoint missed the cloud.
// Shade the optical centroid once after accumulating its sub-steps.
fn optical_step(rd: vec3<f32>, width: f32, dist: f32, start_m: f32, span: f32,
                probe: CloudProbe, optical_depth: f32) -> OpticalStep {
    let coarse = probe.material;
    let opacity = 1.0 - exp(-coarse.x * span);

    if (optical_depth <= REFINE_START) {
        return OpticalStep(coarse, dist, opacity, width, probe.relief);
    }
    let limit = select(6u, 10u, u_atmo.cam_vel_and_quality.w > 0.5);
    // Resolve the near face with about three samples per step. Grow the
    // last interval continuously instead of rescaling all previous ones.
    let stride_max = select(63.0, 139.0, !SINGLE_DECK && coarse.w > 0.95);
    // Just outside cloud, a wisp can occupy a large patch of screen
    // while falling between the usual three samples. Resolve a fourth
    // sub-step there without lengthening the whole ray or storm march.
    let thin = u_atmo.cam_vel_and_quality.w > 0.5 && deck_count() > 0u && coarse.w < 0.5;
    let close = select(0.0, 1.0 - smoothstep(1350.0, 2850.0, dist), thin);
    let interval = clamp(span / (3.0 + close), mix(10.0, 7.0, close), stride_max);
    let stride = max(interval, span / f32(limit));
    // Only recover finer structure after refinement has taken full effect, or
    // where the cloud is close enough to show it although each step is short.
    // Use the same footprint for density and self-shadowing.
    let resolved = min(width, sample_width(stride, dist));
    let shown = max(smoothstep(2.7, 4.7, optical_depth), 1.0 - smoothstep(900.0, 2600.0, dist));
    let footprint = mix(width, resolved, shown);
    var alpha = 0.0;
    var moment = 0.0;
    var relief = 0.0;
    var material = vec4<f32>(0.0);
    for (var j = 0u; j < limit; j++) {
        let start = f32(j) * stride;
        let dt = min(stride, span - start);
        if (dt < 0.001) { break; }
        let offset = start + 0.5 * dt;
        let sample = sample_column(rd * (start_m + offset), footprint, 1.0, 1.0, 0.0);
        let weight = (1.0 - alpha) * (1.0 - exp(-sample.material.x * dt));
        alpha += weight;
        material += weight * sample.material;
        relief += weight * sample.relief;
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
    return OpticalStep(mix(coarse * opacity, material, blend) * inv, start_m + center, combined, footprint,
        mix(probe.relief * opacity, relief, blend) * inv);
}

fn march(rd: vec3<f32>, span: vec2<f32>, jitter: vec2<f32>, light: Illumination, ice: CloudRay) -> CloudSegment {
    let length_m = span.y - span.x;
    let budget = march_budget(span);
    let count = u32(ceil(budget));
    let near = 1.0 - smoothstep(75.0, 750.0, span.x);
    let curve = step_curve(span.x, length_m, budget, near);
    let haze = light.haze * haze_column(cloud_height(rd * span.x));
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
        let optical_depth = step_m * refinement_peak(p, sample_width(0.0, dist), haze * dist);
        let pad = select(0.0, 0.05 + 0.10 * smoothstep(5.0, 38.0, optical_depth), optical_depth > REFINE_START);
        let probe = sample_column(p, width, 1.0, 1.0, pad);
        if (probe.material.x <= 0.000002 && probe.support <= 0.0) { continue; }
        let sample = optical_step(rd, width, dist, start_m, step_m, probe, optical_depth);
        if (sample.opacity <= 0.00001) { continue; }
        let point = rd * sample.distance_m;
        let seed = fract(jitter.x + f32(i) * 0.381966);
        let tau = solar_depth(sample, point, light.sun, seed);
        let source = cloud_radiance(light, tau, sample, point);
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
    let height = u_atmo.observer_and_time.x;
    var end = min(max(STORM_SIGHT_M, height * 1.5), sea_distance(rd.z));
    if (depth > 0.0) {
        end = min(end, length(world_from_uv_depth(in.uv, depth)));
        if (end < 6.0) { return blocked; }
    }
    let light = lighting(rd);
    let ice = cirrus(rd, min(end, max(155000.0, height * 1.5)), light);
    var path = volume_range(rd, end, max(92000.0, height * 1.45));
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
        pixel.uv = (pixel.clip.xy + ray_offset()) / dims;
        if (extra && !crosses_edge(pixel.uv, dims)) {
            // Transmittance is non-negative for every integrated sample.
            return CloudOutput(vec4<f32>(-1.0), vec2<f32>(0.0));
        }
    }
    let ray = trace_clouds(pixel);
    let distance_km = min(65504.0, ray.distance_m * 0.001);
    return CloudOutput(ray.color, vec2<f32>(distance_km, ray.flash));
}
