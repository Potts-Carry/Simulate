// Integrate the resolved waves over a pixel and transfer unresolved
// variance to sky reflection and solar glitter.
struct Sea {
    normal: vec3<f32>,
    roughness: f32,
    foam: f32,
    crest: f32,
    texture: f32,
    curvature: f32,
};

struct WaterFootprint {
    major: f32,
    minor: f32,
    axis: vec2<f32>,
    directional: f32,
};

// Singular values of J = [dx dy] in wave metres per pixel. Diagonalize
// J J^T in the water plane so rolling the camera cannot swap the taps.
fn water_footprint(dx: vec2<f32>, dy: vec2<f32>) -> WaterFootprint {
    let diagonal = dx * dx + dy * dy;
    let difference = diagonal.x - diagonal.y;
    let twice_xy = 2.0 * (dx.x * dx.y + dy.x * dy.y);
    let gap = length(vec2<f32>(difference, twice_xy));
    let major = sqrt(0.5 * (diagonal.x + diagonal.y + gap));
    // Avoid cancellation in trace - gap at grazing. The determinant of J
    // has magnitude major * minor, including for a collapsed footprint.
    let area = abs(dx.x * dy.y - dx.y * dy.x);
    let minor = min(major, area / max(major, 1e-8));
    // Use the longer eigenvector candidate. Its sign is immaterial to the
    // symmetric taps. A circular footprint has no preferred direction.
    let v = select(vec2<f32>(twice_xy, gap - difference),
                   vec2<f32>(gap + difference, twice_xy), difference >= 0.0);
    let axis = v * (major / max(length(v), 1e-12));
    let directional = smoothstep(0.05, 0.45, (major - minor) / max(major, 1e-8));
    return WaterFootprint(major, minor, axis, directional);
}

// Integrate along the long axis of a projected pixel at grazing angles.
// Cap the tap spacing before the octave fades out to avoid aliasing again
// if neighbouring taps span more than the shortest wavelength.
fn wave_sample(waves: texture_2d<f32>, uv: vec2<f32>, axis: vec2<f32>, directional: f32) -> vec4<f32> {
    let center = textureSampleLevel(waves, repeat_sampler, uv, 0.0);
    let span = length(axis);
    let weight = directional * smoothstep(0.018, 0.070, span);
    if (weight <= 0.0 || u_atmo.cam_vel_and_quality.w < 0.5) {
        return center;
    }
    let shift = axis * min(0.34, 0.041 / span);
    let left = textureSampleLevel(waves, repeat_sampler, uv - shift, 0.0);
    let right = textureSampleLevel(waves, repeat_sampler, uv + shift, 0.0);
    return mix(center, (center + left + right) / 3.0, weight);
}

// In a cyclone the wind veers around the eye. Blend the direction into
// the prevailing wind at the same radius as surface_wind.
fn surface_flow(p: vec2<f32>) -> vec2<f32> {
    let theta = radians(draw.weather.y);
    var dir = -vec2<f32>(sin(theta), cos(theta));
    let eye = u_atmo.field.cyclone;
    let storm = u_atmo.field.vortex;
    if (storm.x > 0.0) {
        let d = p - eye.xy;
        let radial = d / max(length(d), 1.0);
        let tangent = storm.z * vec2<f32>(-radial.y, radial.x);
        dir = mix((tangent - 0.25 * radial) * 0.97, dir, smoothstep(0.81 * eye.w, eye.w, length(d)));
    }
    return dir;
}

// White water begins where the horizontal wave Jacobian contracts.
// Wind tears it into filaments. Two advecting scales leave gaps between
// the initial spill and the thinner downwind froth.
fn white_water(p: vec3<f32>, fold: f32, wind: f32, footprint: f32, bubbles: f32) -> f32 {
    let gust = smoothstep(8.0, 32.0, wind);
    let gale = smoothstep(24.0, 52.0, wind);
    let limit = 0.088 + 0.113 * gust + 0.202 * gale;
    let resolved = 1.0 - smoothstep(0.4, 11.0, footprint);
    let breaking = smoothstep(limit * 0.42, limit * 1.57, fold);
    let spray = (0.008 + 0.037 * gust + 0.128 * gale) * (0.28 + bubbles);
    let average = (breaking * 0.43 + spray) * (1.0 - smoothstep(14.0, 145.0, footprint));
    if (resolved <= 0.0 || u_atmo.cam_vel_and_quality.w < 0.5) { return average; }
    if (breaking + gust < 0.005) { return average; }
    let q = cloud_world(p);
    let dir = -surface_flow(p.xy);
    let flow = dir.x * u_atmo.field.east.xyz + dir.y * u_atmo.field.north.xyz;
    let time = draw.sky_zenith.w;
    let mass = surf_noise(q, flow * (0.18 * wind), time, 3.6, 64.0);
    let froth = surf_noise(q + (mass.gba - 0.48) * 5.6, flow * (0.09 * wind), time, 2.1, 16.0);
    let fine = 1.0 - smoothstep(0.22, 1.9, footprint);
    let grain = surf_noise(q + 1.7 * froth.gba, flow * 1.31, time, 1.7, 4.0);
    let variation = dot(mass.gba - vec3<f32>(0.48), vec3<f32>(0.81, 0.35, 0.57))
        + dot(froth.gba - vec3<f32>(0.48), vec3<f32>(0.78, 0.69, 0.42))
        + dot(grain.gba - vec3<f32>(0.48), vec3<f32>(0.55, 0.43, 0.25)) * fine;
    let lace = 1.0 - smoothstep(0.02, 0.13, abs(froth.g + grain.b * 0.20 - 0.58));
    let veil = smoothstep(0.15, 0.65, 0.47 * breaking + variation);
    let spill = (0.18 + 0.74 * breaking) * veil + 0.36 * lace * breaking;
    // Filter along the wind vector without rotating the domain. This
    // preserves continuity when the globe-fixed texture origin wraps.
    var streak = 0.0;
    if (gust > 0.02) {
        // Limit the advected distance to avoid stretching the foam as
        // the local wind veers during a long flight through the vortex.
        let plume = q + (mass.gba - 0.48) * 1.3;
        let a = surf_noise(plume + flow * 0.94, flow * 3.8, time, 2.6, 16.0);
        let b = surf_noise(plume, flow * 3.8, time, 2.6, 16.0);
        let c = surf_noise(plume - flow * 0.94, flow * 3.8, time, 2.6, 16.0);
        let weight = dot((a + b + c) / 3.0, vec4<f32>(0.35, 0.30, 0.35, 0.0));
        streak = smoothstep(0.47, 0.68, weight) * (0.043 * gust + 0.15 * gale);
    }
    let foam = spill * smoothstep(0.19, 0.91, fold / limit)
        + spray * max(0.0, 0.49 + 0.91 * variation) + streak;
    return mix(average, foam, resolved);
}

// Each splash expands and dies within its cell. Stagger two populations
// of impacts and re-seed every drop deterministically on the flight clock.
// The integer cell periods divide the same 16 km wrap as the spectrum.
fn raindrop(q: vec2<f32>, t: f32) -> vec2<f32> {
    let cell = vec2<i32>(floor(q)) & vec2<i32>(32767);
    let cycle = t + hash2(cell);
    let event = cell + vec2<i32>(13, 71) * i32(floor(cycle));
    let seed = vec2<f32>(hash2(event + vec2<i32>(37)), hash2(event - vec2<i32>(61)));
    let p = fract(q) - 0.31 - 0.38 * seed;
    let d = length(p);
    let age = fract(cycle);
    let front = d - 0.305 * age;
    let fade = smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(0.36, 1.0, age))
        * (1.0 - smoothstep(0.21, 0.31, d));
    let ripple = (front * 18.0) * exp(-170.0 * front * front);
    return p * (ripple * fade / max(d, 0.02));
}

struct SpectrumSamples {
    swell: vec4<f32>,
    chop: vec4<f32>,
    ripple: vec4<f32>,
    capillary: vec2<f32>,
    curvature: f32,
};

fn sample_spectra(domain: WaveDomain, pixel: WaterFootprint, fine: f32) -> SpectrumSamples {
    let wp = domain.wp;
    let warp = domain.warp;
    let drift = domain.drift;
    let uv = wp + warp;
    let axis = pixel.axis;
    let swell = wave_sample(wave_c0, uv / 256.0, axis / 256.0, pixel.directional);
    let short_uv = (wp - warp * 0.37 + drift * 1.27) / 64.0;
    let short = wave_sample(wave_c1, short_uv, axis / 64.0, pixel.directional);
    if (fine <= 0.0) {
        return SpectrumSamples(swell, short, vec4<f32>(0.0), vec2<f32>(0.0), 0.0);
    }
    let ripple_uv = (uv + drift.yx * 0.68 - vec2<f32>(5.4, 11.7)) / 8.0;
    let ripple = wave_sample(wave_c2, ripple_uv, axis / 8.0, pixel.directional);
    // Rotate a second train of capillary waves by a 3-4-5 triangle.
    // Both axes still tile exactly across the 16,384 m world wrap.
    let crosswind = mat2x2<f32>(vec2<f32>(4.0, 3.0), vec2<f32>(-3.0, 4.0));
    let secondary_uv = crosswind * (wp - warp * 0.44 + 1.65 * drift) / 32.0;
    let secondary = wave_sample(wave_c2, secondary_uv, crosswind * axis / 32.0, pixel.directional);
    let capillary = ripple.xy * 0.84 + transpose(crosswind) * secondary.xy * 0.13;
    // Only the ripple cascade stores a Laplacian in the height lane.
    let curvature = 0.84 * ripple.z + 0.8125 * secondary.z;
    return SpectrumSamples(swell, short, ripple, capillary, curvature);
}

struct WaveWeights {
    coarse: f32,
    medium: f32,
    fine: f32,
};

fn resolved_weights(footprint: f32) -> WaveWeights {
    let coarse = inverseSqrt(1.0 + pow(footprint / 17.0, 4.0));
    let medium = inverseSqrt(1.0 + pow(footprint / 4.2, 3.0));
    // Even the longest rotated ripple spans only 6.4 m. At two pixels
    // per period its entire contribution belongs in unresolved_roughness.
    if (footprint >= 3.2) { return WaveWeights(coarse, medium, 0.0); }
    let fade = 1.0 - smoothstep(1.0, 3.2, footprint);
    let fine = fade * inverseSqrt(1.0 + pow(footprint / 0.55, 3.0));
    return WaveWeights(coarse, medium, fine);
}

fn resolved_normal(samples: SpectrumSamples, wp: vec2<f32>, gain: vec3<f32>,
                   strength: f32, rain: f32, footprint: f32) -> vec3<f32> {
    var slopes = (samples.swell.xy * gain.x + samples.chop.xy * gain.y
        + samples.capillary * gain.z) * strength;
    let t = draw.sky_zenith.w;
    if (rain > 0.01 && footprint < 0.21 && u_atmo.cam_vel_and_quality.w > 0.5) {
        let q = wp * 2.0;
        let taps = raindrop(q, 2.4 * t) + raindrop(q + 0.5, 2.8 * t + 51.21);
        slopes += taps * (0.088 * rain * (1.0 - smoothstep(0.095, 0.21, footprint)));
    }
    let tilt = slopes * inverseSqrt(1.0 + 4.0 * dot(slopes, slopes));
    return normalize(vec3<f32>(-tilt, 1.0));
}

fn unresolved_roughness(w: WaveWeights, wind: f32, rain: f32, gust: f32, lake: bool) -> f32 {
    let rough = select(0.039, 0.023, lake) + sqrt(wind) * 0.0105 + 0.047 * rain
        + 0.014 * (1.0 - w.fine) + 0.032 * (1.0 - w.medium) + 0.048 * (1.0 - w.coarse);
    return rough * mix(0.83, 1.18, gust);
}

fn sea_state(world: vec3<f32>, view: vec3<f32>, shore: f32, footprint: f32, pixel: WaterFootprint, wind: f32, lake: bool) -> Sea {
    let domain = wave_domain(world.xy, view, shore, footprint, lake);
    let w = resolved_weights(footprint);
    let waves = sample_spectra(domain, pixel, w.fine);
    let local_sea = sqrt((wind + 5.0) / (min(draw.weather.x, 35.0) + 5.0));
    // A short fetch leaves smooth lanes in the lee of a lake shore.
    // The swell floor in the ocean spectrum is for open water.
    let fetch = mix(0.68, 1.0, smoothstep(0.0, 80.0, shore));
    let breeze = select(1.0, (0.34 + 0.66 * smoothstep(0.0, 7.0, wind)) * fetch, lake);
    let strength = (0.49 + 0.57 * domain.field + 0.46 * domain.gust) * local_sea * breeze;
    let shore_damp = mix(0.46, 1.0, smoothstep(1.0, 56.0, shore));
    let swell_gain = select(1.18, 0.30, lake) * w.coarse * shore_damp;
    let chop_gain = select(1.0, 0.74, lake) * w.medium;
    let rain = select(u_atmo.weather_params.w, 0.0, u_atmo.viewport_and_flags.z > 0.5);
    let gain = vec3<f32>(swell_gain, chop_gain, w.fine);
    let n = resolved_normal(waves, domain.wp, gain, strength, rain, footprint);
    let rough = unresolved_roughness(w, wind, rain, domain.gust, lake);
    let whitecaps = smoothstep(4.5, 18.0, wind) * select(1.0, 0.24, lake);
    var foam = 0.0;
    if (whitecaps > 0.0) {
        let fold = (waves.swell.w * 1.24 * w.coarse + waves.chop.w * 0.80 * w.medium
            + waves.ripple.w * 0.62 * w.fine) * strength;
        foam = whitecaps * white_water(world, fold, wind, footprint, domain.bubbles);
    }
    return Sea(n, rough, min(foam, 0.88),
        max(waves.swell.z * swell_gain + waves.chop.z * chop_gain, 0.0), domain.bubbles,
        waves.curvature * w.fine * strength);
}
