// Solar attenuation, skylight and multiple scattering along the view ray.

// How much of a cyclone's own lighting a point gets. A storm on the horizon must not change
// the light on the clouds around the viewer.
fn cyclone_share(p: vec3<f32>) -> f32 {
    if (SINGLE_DECK || u_atmo.field.vortex.x <= 0.0) { return 0.0; }
    let eye = u_atmo.field.cyclone;
    return 1.0 - smoothstep(eye.w, eye.w + STORM_SKIRT_M, distance(p.xy, eye.xy));
}

// How much of a point's light is that of the eyewall, which has a model of its own. The bands
// outside it stand in the open and take their light like any other storm.
fn eyewall_share(p: vec3<f32>) -> f32 {
    let eye = u_atmo.field.cyclone;
    return cyclone_share(p) * (1.0 - smoothstep(1.6, 3.0, distance(p.xy, eye.xy) / max(eye.z, 1.0)));
}

fn light_depth(p: vec3<f32>, sun: vec3<f32>, distance: f32, width: f32, jitter: f32) -> f32 {
    var tau = 0.0;
    var t = 0.0;
    let high = u_atmo.cam_vel_and_quality.w > 0.5;
    let near = high && distance < 13000.0;
    let gap = sun_gap(p, sun);
    // Resolve the first few tens of metres of self-shadow on sunlit lobes
    // while still reaching the far side of a thick cloud.
    // The last interval and extra near-field erosion vanish together.
    // Wider intervals cross the kilometre-scale eyewall in fewer probes.
    let detail = light_detail(near, distance);
    let rotating = high && cyclone_share(p) > 0.5;
    var dt = mix(select(36.0, 52.0, rotating), select(16.0, 17.0, rotating), detail);
    let tail = select(6u, 4u, rotating);
    let count = select(4u, tail + select(0u, 1u, near), high);
    let growth = select(2.85, select(2.19, 3.30, rotating), high);
    let spread = mix(0.03, 0.10, smoothstep(100.0, 700.0, distance));
    // Light wanders a hundred metres through a cloud before it leaves, so buds smaller than
    // that hardly darken the creases between them. From afar their shadows look like pits, so
    // probe a wider part of the cloud there.
    let away = smoothstep(1500.0, 6000.0, distance);
    let shown = detail * select(mix(0.75, 0.0, away), 1.0, rotating);
    let blur = select(130.0 * away, 0.0, rotating);
    for (var i = 0u; i < count; i++) {
        if (i == tail) { dt *= detail; }
        let phase = sample_phase(jitter, i, 0.5698403);
        let along = t + dt * (0.485 + spread * (phase - 0.5));
        let s = along + select(0.0, gap.y, along >= gap.x);
        let cone = max(max(width * 0.95, dt * 0.48), blur);
        let sample = volume_sample(p + sun * s, cone, select(0.0, shown, i < 4u));
        let depth = sample.x * dt;
        // Far shadow samples subtend a cone. A single dense hit in a
        // large interval must not switch off the whole direct lobe.
        let unresolved = smoothstep(60.0, 390.0, dt);
        tau += depth / (1.0 + 0.28 * unresolved * depth);
        if (tau >= 18.0) { break; }
        t += dt;
        dt *= growth;
    }
    return tau;
}

fn phase_lobe(mu: f32, g: f32) -> f32 {
    let denom = max(1.0 + g*g - 2.0 * g * mu, 0.001);
    return (1.0 - g*g) * inverseSqrt(denom * denom * denom);
}

// Light a thick cloud returns towards the eye per unit of sunlight, at an optical depth
// `tau` from its sunlit face. The lit face matches path-traced slabs of droplets that
// absorb nothing. A real cloud also loses light through its sides, so the two slow terms
// sink faster than they do in a slab. That loss is what models its turrets.
fn scattered_sun(tau: f32, light: Illumination, cyclone: f32) -> f32 {
    // Each diffuse lobe falls quickly at first, which rounds the buds on a lit face, and
    // then slowly, which leaves the holes between them grey instead of black. The slow part
    // must still die out in the depths. Shade that sunlight leaks into is flat and pale,
    // and real shade takes its blue and its shape from the sky.
    // The eyewall of a cyclone has its own model of the light in its depths.
    let rate = mix(vec4<f32>(0.36, 0.17, 0.60, 0.25), vec4<f32>(0.42, 0.26, 0.75, 0.42), cyclone);
    let slow = mix(0.5, 0.4, cyclone);
    let falls = exp(-rate * tau);
    let glow = 1.14 * light.glow * mix(falls.x, falls.y, slow);
    let back = 1.14 * light.back * mix(falls.z, falls.w, slow);
    return light.beam * exp(-3.0 * tau) + glow + back + 0.16 / (1.0 + 0.45 * tau);
}

// The shape of a whole cumulus as light sees it. Its crown stands clear of its neighbours, and
// its foot sits between them and under its own shoulders, further than the solar march looks.
fn crown_light(h: f32) -> f32 {
    return mix(0.66, 1.0, smoothstep(0.0, 0.70, h));
}

// Sunlight that a field of clouds sends back into the air between them, as a share of the
// beam. The sky table knows only the dark ground, and with that alone far clouds sink into
// blue. Under a deck, in mist and in a cyclone the air has its own light. A closed deck
// must melt into the sky at the horizon, so it gets none.
fn cloud_glow(mist: f32) -> f32 {
    let cover = u_atmo.cloud_params.x;
    return 0.24 * smoothstep(0.02, 0.15, cover) * (1.0 - smoothstep(0.65, 0.95, cover)) * (1.0 - mist);
}

// How far the eye itself is inside dense cloud, where every beam has lost its colour.
fn inside_storm() -> f32 {
    return smoothstep(0.25, 0.9, u_atmo.cloud_params.w);
}

// Diffuse light over a cloud: the open sky, and the sunlit clouds and haze around it. The
// neighbours return white light, so shaded cloud is grey with some blue in it, not blue.
// Share of the Rayleigh scattering that is overhead at a height, for red, green and blue.
fn sky_share(height: f32) -> vec3<f32> {
    return vec3<f32>(1.0) - exp(-vec3<f32>(0.09, 0.21, 0.50) * exp(-height / RAYLEIGH_SCALE_KM));
}

// The sky table holds the sky over the eye. A cloud far below has more of it overhead.
fn sky_over_clouds(eye: f32) -> vec3<f32> {
    let storm = storm_top_nearby();
    let cloud = max(1.4, 0.001 * max(u_atmo.cloud_params.z, 0.55 * storm));
    if (eye <= cloud) { return vec3<f32>(1.0); }
    return min(sky_share(cloud) / sky_share(min(eye, 60.0)), vec3<f32>(6.0));
}

fn sky_dome(sun: vec3<f32>, direct: vec3<f32>, height: f32, radius: f32) -> vec3<f32> {
    let edge = horizon_elevation(height, radius);
    let ahead = vec3<f32>(normalize(sun.xy + vec2<f32>(1e-5, 0.0)) * 0.87, 0.49);
    let side = vec3<f32>(-ahead.y, ahead.x, ahead.z);
    let ring = clear_sky(ahead, sun, edge) + 2.0 * clear_sky(side, sun, edge)
        + clear_sky(vec3<f32>(-ahead.xy, ahead.z), sun, edge);
    let open = 0.36 * clear_sky(vec3<f32>(0.0, 0.0, 1.0), sun, edge) + 0.16 * ring;
    // Three wavelengths leave the integral a little violet, so return some green to it.
    return open * sky_over_clouds(height) * vec3<f32>(1.52, 1.78, 1.60) + direct * (0.024 + 0.060 * smoothstep(0.0, 0.6, sun.z));
}

struct Illumination {
    sun: vec3<f32>,
    direct: vec3<f32>,
    mixed: vec3<f32>,
    bounce: vec3<f32>,
    ground: vec3<f32>,
    interior: vec3<f32>,
    air: vec3<f32>,
    far_air: vec3<f32>,
    glow_air: vec3<f32>,
    phase: f32,
    beam: f32,
    glow: f32,
    back: f32,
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
    // Sunset light on cloud is gold turning to peach. Too little green makes it magenta.
    let tint = mix(vec3<f32>(1.0), vec3<f32>(1.34, 0.95, 0.66), low);
    // A camera balanced for daylight sees sunlight above the haze as white, not cream.
    let balance = mix(vec3<f32>(1.0), vec3<f32>(0.965, 1.0, 1.075), 1.0 - low);
    let direct = solar * tint * balance * power;
    // Light that reaches the depths of a storm has mixed with skylight on the way. Only
    // the outer face keeps the colour of a low sun.
    let mixed = dot(direct, vec3<f32>(0.2126, 0.7152, 0.0722)) * vec3<f32>(0.93, 1.0, 1.10);
    let bounce = sky_dome(sun, mix(direct, mixed, 0.75), min(height, ATMO_HEIGHT_KM - 0.1), rg);
    // Sea and land return a tenth or so of the daylight that reaches them.
    let ground = vec3<f32>(0.085, 0.10, 0.11) * (direct * max(sun.z, 0.0) * 0.81 + bounce);
    let mist = mist_weight();
    let far_air = far_airlight(rd, sun);
    let air = airlight(rd, sun, 1.0);
    let phase = 0.5 + 0.30 * phase_lobe(mu, 0.61) + 0.19 * phase_lobe(mu, -0.32)
        + 0.065 * min(40.0, phase_lobe(mu, 0.90));
    let beam = 0.82 * min(28.0, phase_lobe(mu, 0.86));
    let glow = 0.62 * phase_lobe(mu, 0.357);
    let back = 1.02 * phase_lobe(mu, -0.178);
    let haze = cloud_haze(mist);
    // Deep in a cloud, multiply scattered daylight is nearly neutral.
    // The sky-facing hemisphere still receives more light than the ground.
    let skylight = 0.70 + 0.52 * smoothstep(-0.85, 0.87, rd.z) + 0.18 * mu;
    let interior = (bounce * 0.62 + mixed * 0.125) * skylight;
    return Illumination(sun, direct, mixed, bounce, ground, interior, air, far_air, cloud_glow(mist) * mixed, phase, beam, glow, back, day, haze);
}

// Share of the haze at the ground that lies on the way to a cloud at `altitude`. Haze thins
// out with height, as `aerial_transmittance` has it for the land, so from high up far clouds
// stay white. In mist and rain the whole lower air is thick.
fn haze_column(altitude: f32) -> f32 {
    let alt = u_atmo.observer_and_time.x;
    let mist = min(1.0, 7600.0 / max(alt, 1.0)) * (1.0 - 0.38 * smoothstep(2400.0, 7800.0, alt));
    let h = 0.001 * max(vec2<f32>(alt, altitude), vec2<f32>(0.0));
    // `cloud_haze` already takes this mean for an eye below the clouds.
    var clear = (0.44 * density_column(h.x, h.y, MIE_SCALE_KM) + 0.56 * density_column(h.x, h.y, 3.2)) / 0.52;
    // Rain has washed the air around a hurricane. Seen from above its lowest kilometre, the
    // sea under the bands stays clear, so their feet must not fade out over it.
    if (u_atmo.field.vortex.x > 0.0) { clear *= mix(1.0, 0.4, smoothstep(0.9, 2.6, h.x)); }
    return mix(clear, mist, mist_weight());
}

struct EyeLight {
    inner: f32,
    beam: f32,
    scatter: f32,
    wall_bounce: f32,
};

fn eye_lighting(sun: vec3<f32>, p: vec3<f32>, altitude: f32, distance: f32, m: vec4<f32>, tau: f32) -> EyeLight {
    let eye = u_atmo.field.cyclone;
    // The solar march resolves local shadows. The far side of a deep
    // eyewall lies beyond that march, so project the beam through the
    // upper opening and approximate the light returned by its lit side.
    let storm = u_atmo.field.vortex;
    if (SINGLE_DECK || altitude < storm.w || altitude >= storm.x) {
        return EyeLight(0.0, 1.0, 0.0, 0.0);
    }
    let h = m.y;
    let spot = (p.xy - eye.xy) / eye.z;
    let x = length(spot);
    let storm_top = storm.x;
    var inner = (1.0 - smoothstep(0.93, 1.32, x)) * smoothstep(0.0, 0.18, storm.y);
    let aperture = spot + sun.xy * (max(0.0, 0.86 * storm_top - altitude)
        / (max(0.08, sun.z) * eye.z));
    let visible = 1.0 - smoothstep(0.75, 1.065, length(aperture));
    let shoulder = 0.30 + 0.99 * smoothstep(0.25, 0.73, h);
    // The top of the canopy sees the sun even above a shaded recess. The light of the wall
    // stays in the eye, or the rim would glow.
    let overhead = smoothstep(0.3, 0.8, -p.z / max(distance, 1.0));
    inner *= 1.0 - m.w * max(overhead * smoothstep(0.55, 0.87, h), smoothstep(0.70, 0.88, h));
    let shade = mix(0.18, 1.0, m.w);
    let open_sky = mix(1.0, shade * mix(0.025, 1.0, visible), inner);
    let projected = dot(spot, sun.xy);
    let facing = projected / max(x, 0.01);
    let sunlit = smoothstep(-0.02, 0.68, 0.55 * h * sun.z - facing);
    let exposure = 0.353 + 1.52 * exp(-0.58 * tau);
    let below_top = 1.0 - smoothstep(0.68, 0.88, h);
    let wall_light = m.w * inner * below_top * shoulder * (0.032 + 1.95 * sunlit * exposure);
    // The wall opposite the sun lights the adjacent low clouds. Use the
    // signed offset so the two sides meet smoothly at the eye centre.
    let bounce = 0.023 + 0.09 * smoothstep(-0.41, 0.54, -projected);
    return EyeLight(inner, open_sky, wall_light, bounce);
}

fn diffuse_sky(p: vec3<f32>, storm: f32, distance: f32, tau: f32, local: f32) -> f32 {
    // Ambient light penetrates more deeply than the direct beam. Thick
    // pockets are lit mostly by the sky above them.
    let top_light = 0.420 + 0.080 * local + 0.020 * storm;
    var sky_access = mix(top_light, 1.0, exp(-tau * 0.28));
    // Two distances distinguish small occluders from a deep recess.
    // The cyclone already models the longer path to the sky aperture.
    let falloff = mix(1.0, 2.8, storm);
    let occlusion = smoothstep(0.58, 2.32, tau) * (1.0 - 0.55 * local)
        * (1.0 - smoothstep(5000.0, 11900.0, distance / falloff));
    if (u_atmo.cam_vel_and_quality.w > 0.5 && occlusion > 0.0) {
        // The side of a tower takes its light from the open air beside it, not from above.
        // Look out towards the eye, which must be on the open side, and no further than the
        // smallest billow that shows at this distance.
        let reach = mix(clamp(0.03 * distance, 6.0, 31.0), 31.0 * falloff, storm);
        let open_side = normalize(vec3<f32>(0.0, 0.0, 1.0) - (1.0 - storm) * 0.9 * normalize(p));
        let near = volume_sample(p + open_side * reach, max(6.0, distance * 0.002), 1.0).x;
        var far = near * 0.50;
        if (cyclone_share(p) < 0.5) {
            far = volume_sample(p + vec3<f32>(0.0, 0.0, 135.0 * falloff), max(53.0, distance * 0.0035), 0.0).x;
        }
        let a = exp(-2.06 * max(reach, 16.0) * near);
        let b = 1.0 / (1.0 + 141.0 * falloff * far);
        let open = mix(0.58, 0.63, storm) + mix(0.66, 1.01, storm) * a + 0.43 * b;
        sky_access *= mix(1.0, open, occlusion);
    }
    return sky_access;
}

fn cloud_radiance(light: Illumination, tau: f32, seen: OpticalStep, p: vec3<f32>) -> vec4<f32> {
    let m = seen.material;
    let distance = seen.distance_m;
    let h = m.y;
    let storm = m.w * (1.0 - smoothstep(0.38, 0.94, h));
    let altitude = cloud_height(p);
    let eye = eye_lighting(light.sun, p, altitude, distance, m, tau);
    let inner = eye.inner;
    // A storm kilometres deep loses less light through its far side than a small cloud.
    // The ice of an anvil lets much of the sunlight through to the air below it.
    let ice = light.daylight * m.w * (1.0 - inner) * smoothstep(0.62, 0.80, h);
    let energy = 1.0 + 0.20 * m.w * (1.0 - inner) - 0.42 * storm * (1.0 - 0.80 * inner) - 0.42 * ice;
    // Suppress the leading edge of very thin samples, while retaining
    // the forward-scattered rim when looking towards the sun.
    let powder = 1.0 - exp(-m.x * 90.0);
    // A glaciated anvil is thin all through, so there is no leading edge to suppress.
    let rim = max(smoothstep(1.1, 5.0, light.phase), m.w * smoothstep(0.62, 0.84, h));
    // At close range a single shadow probe can dominate the view.
    // Ease towards diffuse illumination in the last few extinction lengths.
    let local = 1.0 - smoothstep(26.0, 155.0, distance);
    let beam = mix(light.direct, light.mixed, max(smoothstep(1.5, 9.0, tau), storm * inside_storm()));
    let cyclone = cyclone_share(p);
    let crown = mix(crown_light(h), 1.0, m.w);
    let direct = beam * scattered_sun(tau, light, cyclone) * crown * mix(0.30 + 0.70 * powder, 1.0, rim);
    let sky_access = diffuse_sky(p, m.w, distance, tau, local);
    let up = (0.30 + 0.62 * h) * sky_access;
    var ambient = light.bounce * up + light.ground * (1.0 - h) * (0.45 + 0.55 * local);
    // A bud that swells out of the shaded side sees more of the sky than the crease beside it.
    ambient *= clamp(1.0 + 6.0 * seen.relief * smoothstep(0.6, 4.0, tau), 0.55, 1.45);
    // Light wanders far through a tower and leaves by its shaded side, so that side stays
    // brighter and greyer than the sky behind it.
    let wall = eyewall_share(p);
    if (wall < 1.0) {
        // The sunlit towers all around return more white light in a hurricane than near a lone storm.
        let returned = mix(0.055, 0.12, cyclone) * light.mixed * (0.45 + 0.55 * h);
        ambient += (1.0 - wall) * m.w * light.daylight * (0.35 * ambient + returned);
    }
    let inside = smoothstep(1.45, 7.2, tau) * (1.0 - smoothstep(40.0, 200.0, distance));
    if (inside > 0.0) {
        // The bulk extinction saturates inside dense cores. Resolve the last
        // few tens of metres of diffuse light through wind-advected wisps.
        let q = cloud_world(p - vec3<f32>(transport_en() * u_atmo.observer_and_time.z, 0.0));
        let wisp = textureSampleLevel(detail_3d, repeat_sampler, q / 1024.0, 0.0);
        let fill = dot(wisp.rgb - vec3<f32>(0.48), vec3<f32>(0.52, 0.22, 0.06));
        let access = (0.67 + 0.81 * h) * clamp(1.0 - fill, 0.77, 1.23);
        ambient = mix(ambient, light.interior * access, inside);
    }
    let night = vec3<f32>(0.004, 0.007, 0.015) * (1.0 + 2.0 * u_atmo.moon_dir_and_vis.w);
    let diffuse = ambient + night * mix(0.30 + 1.05 * up, 1.0, light.daylight);
    var flash = 0.5 * u_atmo.wind_and_post.z;
    let glow = m.z + (1.0 - m.w) * flash_spill(p, altitude);
    if (glow > 0.0) {
        // Cloud between here and the channel gives the lit side its shape.
        let toward = normalize(flash_centre(p) - vec3<f32>(p.xy, altitude));
        let step = clamp(distance * 0.012, 90.0, 420.0);
        let near = volume_sample(p + toward * step, max(40.0, distance * 0.004), 0.4).x;
        flash += glow * mix(0.30, 1.0, exp(-0.55 * step * near));
    }
    let reflected = light.daylight * eye.scatter * (0.02 + 1.72 * sky_access) *
        (light.direct * vec3<f32>(0.24, 0.29, 0.35) + light.bounce * 0.15);
    let eye_sky = mix(1.0, 0.35 + 0.38 * m.w, inner);
    let bounced = inner * (1.0 - m.w) * (eye.wall_bounce + 0.028 * sky_access) *
        (light.direct * vec3<f32>(0.78, 0.86, 0.97) + light.bounce * 0.51);
    let source = (direct * eye.beam + diffuse * eye_sky) * energy + reflected + bounced;
    let lower = 1.0 - smoothstep(2500.0, 9200.0, altitude);
    // Sinking air keeps the eye dry and clear above the spray near the sea.
    let spray = 1.0 - inner * mix(0.55, 0.12, lower);
    let fade = exp(-light.haze * distance * haze_column(altitude) * spray);
    // Air scatters blue out of a long sightline first, so far clouds turn warm and pale.
    let molecules = RAYLEIGH_SCATTER_KM * distance * 0.001
        * density_column(max(u_atmo.observer_and_time.x * 0.001, 0.0), altitude * 0.001, RAYLEIGH_SCALE_KM);
    // The airlight in front is graded, so grade the loss with it or far cloud turns pink.
    let loss = mix(molecules, vec3<f32>(dot(molecules, vec3<f32>(0.25, 0.45, 0.30))), 0.55);
    let clarity = fade * exp(-loss * (1.0 - 0.35 * inner));
    // Beyond the visibility range, cloud, water and terrain converge on
    // the same airlight. A dark shelf must not silhouette through dense rain.
    let clear = 1.0 - smoothstep(0.00032, MIST_EXTINCTION, light.haze);
    // The wall shades the air inside the eye, so less light is scattered in front of it.
    let near_air = light.air * (1.0 - 0.45 * inner * clear) *
        (1.0 - 0.12 * storm * clear * (1.0 - inner));
    // Fade the local tint over the last few optical depths so the far
    // edge of a high deck blends into the sky along this same ray.
    // Where the clouds end, their light in the air must end too, or a deck of fog would meet
    // the sky in a hard line.
    let lit_air = light.glow_air * (1.0 - wall) * (1.0 - smoothstep(30000.0, 80000.0, distance));
    // A storm far beyond the decks stands behind more air than haze. Level sightlines that
    // long end in the pale strip of sky at the horizon, and its foot must sink into it.
    let beyond = smoothstep(90000.0, 180000.0, distance) * smoothstep(-0.22, -0.12, p.z / max(distance, 1.0));
    let air = mix(light.far_air, near_air, smoothstep(0.03, 0.62, fade) * (1.0 - beyond)) + lit_air;
    return vec4<f32>(mix(air, source, clarity), flash * fade);
}

// Short paths in a thin ice plume seldom intersect another dense core.
// Blend to a local estimate there, retaining the full beam at its root.
fn solar_depth(step: OpticalStep, point: vec3<f32>, sun: vec3<f32>, seed: f32) -> f32 {
    let m = step.material;
    let thin = m.w * smoothstep(0.57, 0.78, m.y) * (1.0 - smoothstep(0.00053, 0.00165, m.x));
    let local = m.x * 260.0;
    if (!SINGLE_DECK && thin >= 1.0) { return local; }
    return mix(light_depth(point, sun, step.distance_m, step.width_m, seed), local, thin);
}
