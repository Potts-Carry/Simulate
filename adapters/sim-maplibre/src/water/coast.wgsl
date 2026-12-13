struct Shore {
    distance_m: f32,
    beach: f32,
    port: f32,
};

// Merge the exact local survey into the interpolated far field before
// reaching either the edge of the texture or the end of its support.
fn local_shore(p: vec3<f32>, vertex_m: f32, lake: bool) -> Shore {
    let coverage = shore_coverage(p);
    if (coverage <= 0.0) { return Shore(vertex_m, 0.0, 0.0); }
    let field = textureSampleLevel(shore_map, skyview_sampler, shore_uv(p.xy), 0.0) * SHORE_REACH_M;
    let d = select(field.x, field.y, lake);
    let distance_m = max(d, vertex_m * smoothstep(0.78, 1.0, d / SHORE_REACH_M));
    let coast = select(coverage, 0.0, lake);
    let beach = coast * (1.0 - smoothstep(5.0, 24.0, field.z - d))
        * (1.0 - smoothstep(50.0, SHORE_REACH_M, field.z));
    let port = coast * (1.0 - smoothstep(13.0, 40.0, field.w - d))
        * (1.0 - smoothstep(45.0, SHORE_REACH_M, field.w)) * (1.0 - beach);
    return Shore(mix(vertex_m, distance_m, coverage), beach, port);
}

// The direction of increasing depth is normal to a smoothed waterline.
// Average across a few metres so a single rock does not turn a whole swell.
fn offshore(p: vec2<f32>) -> vec2<f32> {
    let uv = shore_uv(p);
    let tap = vec2<f32>(4.0 / SHORE_WIDTH_M, 0.0);
    let x = textureSampleLevel(shore_map, skyview_sampler, uv + tap, 0.0).r
        - textureSampleLevel(shore_map, skyview_sampler, uv - tap, 0.0).r;
    let y = textureSampleLevel(shore_map, skyview_sampler, uv + tap.yx, 0.0).r
        - textureSampleLevel(shore_map, skyview_sampler, uv - tap.yx, 0.0).r;
    let gradient = vec2<f32>(x, y);
    return gradient / max(length(gradient), 0.024);
}

// A short fetch cannot sustain open-ocean swells. Probe the distance
// to land along the shore normal. Each sample covers up to 80 m in either
// direction, so even a narrow spit between probes damps the rollers.
// Only use the part of the survey that is actually resident.
fn open_water(p: vec2<f32>, dir: vec2<f32>) -> f32 {
    var clear = 1.0;
    for (var i = 0u; i < 4u; i++) {
        let s = p + dir * (96.0 + 110.0 * f32(i));
        let d = textureSampleLevel(shore_map, skyview_sampler, shore_uv(s), 0.0).r;
        let valid = 1.0 - smoothstep(0.42, 0.49, max(abs(s.x), abs(s.y)) / SHORE_WIDTH_M);
        clear = min(clear, mix(1.0, smoothstep(0.65, 1.0, d), valid));
    }
    return clear;
}

// Blend two overlapping advection intervals so local flow cannot stretch
// flecks indefinitely where the shoreline curves. Both weights and their
// derivatives are continuous when an interval restarts.
fn surf_noise(q: vec3<f32>, flow: vec3<f32>, t: f32, interval: f32, scale: f32) -> vec4<f32> {
    let age = fract(t / interval + vec2<f32>(0.5, 0.0)) - 0.5;
    let a = cloud_noise((q + flow * (age.x * interval)) / scale);
    let b = cloud_noise((q + flow * (age.y * interval)) / scale);
    return mix(a, b, smoothstep(0.0, 0.5, abs(age.x)));
}

struct Surf {
    slope: vec2<f32>,
    foam: f32,
    light: f32,
    wash: f32,
    bubbles: f32,
};

// Wave speed and phase at a given distance from the coast, shared by
// the shore foam and the upward splash when a crest reaches the rocks.
fn shore_wave(d: f32, t: f32) -> vec2<f32> {
    let speed = sqrt(9.81 * 0.064 * (d + 5.0));
    let travel = (speed - sqrt(9.81 * 0.32)) * (2.0 / (9.81 * 0.064));
    return vec2<f32>(speed, (travel + t) * (2.0 * PI / 6.4) - 2.56);
}

// Integrate 1 / sqrt(g h) over a sloping shelf. The same period produces
// faster, longer waves offshore, then successive crests bunch up and spill.
// The origin and the time come from the simulation, including on pause.
fn shoaling(p: vec3<f32>, bank: Shore, bottom: f32, wind: f32, footprint: f32) -> Surf {
    let shore = bank.distance_m;
    let band = (1.0 - bank.port) * (1.0 - smoothstep(40.0, 65.0, shore)) * (1.0 - smoothstep(1.4, 5.6, footprint))
        * (1.0 - smoothstep(485.0, 748.0, length(p.xy)));
    if (band <= 0.001) { return Surf(); }
    let dir = offshore(p.xy);
    let t = draw.sky_zenith.w;
    let globe = cloud_world(p);
    let flow = u_atmo.field.east.xyz * dir.x + u_atmo.field.north.xyz * dir.y;
    let group = surf_noise(globe, flow * 1.2, t, 29.0, 256.0);
    let drift = group.gba - vec3<f32>(0.47);
    let packet = surf_noise(globe + drift * 8.0, flow * 1.75, t, 11.3, 64.0);
    let energy = smoothstep(0.3, 17.0, wind);
    let incidence = dot(dir, -surface_flow(p.xy));
    // Offshore winds still leave swell, while windward faces take more chop.
    let exposure = 0.71 + 0.39 * smoothstep(-0.94, 0.69, incidence);
    let fetch = open_water(p.xy, dir);
    let shallow = max(bank.beach, smoothstep(0.045, 0.23, bottom));
    let exposed = 0.11 + 0.43 * energy;
    let breaker = mix(exposed * mix(0.11, 1.0, fetch), 0.76 + 0.24 * fetch, shallow);
    let force = (0.71 + 0.60 * energy) * band * breaker;
    let sandbar = smoothstep(1.0, 1.84, bottom);
    let open = smoothstep(0.015, 0.10, bottom);
    let shadow = smoothstep(0.08, 0.49, group.g - 0.28 * drift.z);
    let distortion = dot(drift, vec3<f32>(8.8, 4.3, 1.6))
        + dot(packet.gb - vec2<f32>(0.47), vec2<f32>(2.35, 1.15));
    let d = max(shore + distortion, 0.0);
    let wave = shore_wave(d, t);
    let speed = wave.x;
    let phase = wave.y;
    let roll = 0.5 + 0.5 * cos(phase);
    let steep = pow(roll, 6.0);
    let surge = 0.5 + 0.5 * sin(phase * 0.5 + drift.y * 2.1);
    let group_gain = clamp(1.05 + drift.x * 1.30 + 0.30 * (surge - 0.5), 0.35, 1.32);
    let surge_gain = group_gain * exposure * (0.32 + 0.68 * shadow);
    let shelf = 1.0 - smoothstep(20.0 + 7.0 * energy, 39.0 + 15.0 * energy, d);
    let slope = -sin(phase) * (0.18 + 3.42 * steep) / speed;
    let tilt = dir * (slope * force * surge_gain * smoothstep(0.0, 5.0, shore));

    // Two flow speeds leave a slower, torn film behind each roller. The
    // shortest wavelengths blend into diffuse foam before they alias.
    let pull = 0.8 * sin(phase - 0.6) + (packet.a - 0.46);
    let froth = globe + flow * pull + (packet.gba - vec3<f32>(0.47)) * 1.4;
    let medium = surf_noise(froth, flow * 0.87, t, 8.2, 16.0);
    let fine = 1.0 - smoothstep(0.19, 0.93, footprint);
    var grain = vec4<f32>(0.0);
    if (fine > 0.0) {
        grain = surf_noise(froth + (medium.gba - vec3<f32>(0.48)) * 0.53,
            flow * 1.21, t, 4.7, 4.0);
    }
    let fizz = (grain.g + grain.b + grain.a - 1.44) * fine;
    let holes = (medium.g - 0.47) * 0.69 + (medium.b - 0.47) * 0.54 + fizz * 0.34;
    let web = abs(medium.g - 0.5 + (0.27 * (grain.g - 0.5) + 0.09 * fizz) * fine);
    let lace = (1.0 - smoothstep(0.014, 0.096, web)) * (0.72 + 0.28 * fine);
    let breaking = smoothstep(0.11, 0.81, packet.g + holes + drift.x * 0.5);
    let width = 0.31 + 0.46 * breaking + 0.28 * energy;
    let angle = phase + holes * 1.10 + 0.57 * (packet.a - 0.48);
    let front = 1.0 - smoothstep(0.07, width, abs(sin(angle * 0.5)) * 2.0);
    let wake = pow(0.5 + 0.5 * cos(angle - 0.83), 4.0);
    let spill = (front * (0.66 + 0.76 * breaking) + 0.61 * wake * (0.28 + lace + holes))
        * (0.46 + 0.97 * breaking) * surge_gain;
    let churn = smoothstep(0.05, 0.81, spill) * shelf;
    let rim = smoothstep(0.34, 1.0, front) * (0.22 + 0.37 * lace);
    let roller = (churn * (1.03 + 0.46 * fizz) + rim * shelf) * smoothstep(2.0, 13.0, d);
    let fresh = roller * mix(0.32, 1.0, open) * (0.48 + 0.52 * shadow);
    let sand = max(0.72 * bank.beach, smoothstep(0.14, 0.62, bottom));
    let toe = 1.1 + 5.2 * sand + 1.75 * sin(t * 0.98 + drift.z * 2.6) + holes * 2.1;
    let swash = 1.0 - smoothstep(0.21, 3.1 + energy, abs(d - toe - 1.5));
    let wash = smoothstep(-0.65, 1.5, d - toe) * smoothstep(0.7, 5.2, shore);
    let film = (1.0 - smoothstep(4.0, 28.0, d)) * (0.16 + 0.67 * lace + 0.72 * holes)
        * smoothstep(0.02, 0.66, packet.b + 0.3 * (medium.b - 0.47));
    let rebound = 1.0 - smoothstep(0.0, 6.0, shore + distortion + 1.5 * cos(phase));
    let edge = swash * (0.69 + 0.56 * lace + holes)
        + film * (1.0 + 0.66 * bank.beach) + rebound * (0.57 + 0.6 * fizz);
    let runup = 0.64 + 0.36 * max(bank.beach, shadow);
    let foam = clamp(force * (fresh + edge * runup), 0.0, 1.0) * (1.0 - sandbar);
    let light = clamp(0.98 + holes * 0.55 + fizz * 0.55 - 0.16 * sin(phase), 0.44, 1.52);
    let bubbles = force * shelf * (0.23 + 0.78 * wake + 0.48 * steep) * surge_gain;
    return Surf(tilt, foam, light, wash * band, bubbles);
}

// Patchy foam at the wet margin of an exposed sandbar. This is only the
// last few metres of wash, leaving swell direction tied to mapped banks.
fn sandbar_swash(p: vec3<f32>, bar: f32, bottom: f32, wind: f32) -> f32 {
    if (bar <= 0.01 || bottom >= 2.1) { return 0.0; }
    let q = cloud_world(p);
    let t = draw.sky_zenith.w;
    let wave = cloud_noise(q / 64.0);
    let foam = cloud_noise((q + wave.gba * 4.1 + 0.34 * t) / 8.0);
    let fizz = foam.g + 0.55 * foam.b - 0.70;
    let tide = 0.39 + 0.19 * sin(t * 0.98 + 4.1 * (wave.g - 0.48));
    let foam_line = 1.0 - smoothstep(0.03, 0.30, abs(bar - tide + 0.14 * fizz));
    let wet = smoothstep(0.01, 0.26, bar) * (1.0 - smoothstep(1.40, 2.1, bottom));
    return wet * (0.32 + 0.86 * foam_line) * smoothstep(-0.26, 0.22, fizz)
        * (0.48 + 0.37 * smoothstep(0.65, 12.0, wind));
}
