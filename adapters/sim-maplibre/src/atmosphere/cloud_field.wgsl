// Sample the same globe-fixed low frequency volume for clouds and projected
// shadows. All texture periods divide the 65,536 metre CPU wrap exactly.
fn cloud_world(p: vec3<f32>) -> vec3<f32> {
    return u_atmo.field.origin.xyz + p.x * u_atmo.field.east.xyz
        + p.y * u_atmo.field.north.xyz + (p.z + u_atmo.observer_and_time.x) * u_atmo.field.up.xyz;
}

fn cloud_height(p: vec3<f32>) -> f32 {
    return u_atmo.observer_and_time.x + p.z + dot(p.xy, p.xy) * (0.5 / u_atmo.observer_and_time.y);
}

fn transport_en() -> vec2<f32> {
    let theta = u_atmo.wind_and_post.y;
    return -vec2<f32>(sin(theta), cos(theta)) * u_atmo.wind_and_post.x;
}

fn cloud_noise(q: vec3<f32>) -> vec4<f32> {
    return textureSampleLevel(base_3d, repeat_sampler, q, 0.0);
}

fn deck_coordinate(p: vec3<f32>, layer: vec4<f32>, h: f32) -> vec3<f32> {
    let wind = transport_en();
    let shear_s = (h - 0.25) * min(75.0, (layer.z - layer.y) * 0.035);
    let drift = wind * (u_atmo.observer_and_time.z + shear_s);
    let stretch = select(0.88, 0.42, layer.w > 1.5);
    let v = (layer.z - layer.y) * (stretch - 1.0);
    return cloud_world(p - vec3<f32>(drift, 0.0)) + u_atmo.field.up.xyz * ((h - 0.35) * v);
}

// Vary the profile inside the physical shell. Moist columns fill in at
// the foot and grow higher, without shifting either shell intersection.
fn column_height(h: f32, moisture: f32) -> f32 {
    let envelope = smoothstep(0.0, 0.07, h) * (1.0 - smoothstep(0.88, 1.0, h));
    return h + clamp(moisture, -1.0, 1.0) * mix(0.020, -0.052, h) * envelope;
}

// Short undulations at the top of a well-mixed layer. Fade each
// wavelength before its relief aliases into rows of dark spots viewed
// along the inversion. Deeper decks keep the same metre-scale relief.
fn inversion_height(h: f32, sheet: f32, depth: f32, width: f32,
                    column: vec3<f32>, billow: vec4<f32>) -> f32 {
    if (sheet <= 0.0 || h <= 0.60) { return h; }
    var lift = 0.44 * (billow.b - 0.48);
    if (width < 56.0) {
        let warp = column + 195.0 * (billow.gba - vec3<f32>(0.48));
        let ripple = cloud_noise(warp / 1024.0);
        let band = 1.0 - smoothstep(vec3<f32>(10.0, 6.0, 3.0),
            vec3<f32>(56.0, 32.0, 20.0), vec3<f32>(width));
        lift += dot((ripple.gba - vec3<f32>(0.48)) * band, vec3<f32>(0.63, 0.32, 0.16));
    }
    let relief = min(1.0, 580.0 / depth);
    let recess = 0.19 * sheet * relief * clamp(0.26 - lift, 0.0, 0.68);
    return h + recess * smoothstep(0.60, 0.90, h);
}

// Map areal cover to the condensation threshold of a particular noise
// profile. A monotone odd polynomial gives separate control of scattered
// and nearly closed fields. The ordinary cumulus fit uses sky opacity
// from below, the shallow eye fit uses column opacity inside the wall.
fn coverage_bias(cover: f32, fit: vec4<f32>) -> f32 {
    let x = 2.0 * cover - 1.0;
    let xx = x * x;
    return fit.x + x * (fit.y + xx * (fit.z + xx * xx * fit.w));
}

// Convex cells grow from a common condensation level. A slowly varying mask
// links groups of cells, and controls both the cap height and edge breakup.
// Return shape and local height together so the density edge follows the same foot.
fn deck_shape(q: vec3<f32>, p: vec3<f32>, layer: vec4<f32>, h: f32, width: f32) -> vec2<f32> {
    let column = q - u_atmo.field.up.xyz * (h - 0.28) * (layer.z - layer.y) * 0.68;
    // Organize fair-weather cells into streets and larger groups. Both
    // scales follow the same advected column as the individual billows.
    let system = cloud_noise(column / 32768.0);
    let cluster = cloud_noise(column / 16384.0);
    let warped = q + (cluster.gba - vec3<f32>(0.48)) * 525.0;
    let billow = cloud_noise(warped / 8192.0);
    let regional_uv = (u_atmo.cam_vel_and_quality.xy + p.xy) / u_atmo.cam_vel_and_quality.z;
    let edge = max(abs(regional_uv.x - 0.5), abs(regional_uv.y - 0.5));
    let region = textureSampleLevel(weather_2d, repeat_sampler, regional_uv, 0.0);
    let regional = (region.r - u_atmo.cloud_params.x) * (1.0 - smoothstep(0.32, 0.5, edge));
    let cover = clamp(layer.x + regional * 0.24, 0.0, 1.0);
    let organized = dot(system.rg - vec2<f32>(0.35, 0.48), vec2<f32>(0.46, 0.22));
    let group = dot(cluster.rg - vec2<f32>(0.35, 0.48), vec2<f32>(0.72, 0.31)) + organized;
    let growth = dot(billow - vec4<f32>(0.35, 0.48, 0.48, 0.48), vec4<f32>(0.26, 0.44, 0.23, 0.13));
    let flat = layer.w < 0.5;
    let moisture = 2.2 * (cluster.g - 0.48) + 1.2 * (billow.b - 0.48);
    let local_h = column_height(h, moisture);
    let deck_bias = (cover - 0.5) * 0.76 - 0.145 + 0.20 * smoothstep(0.61, 1.0, cover);
    let cumulus = coverage_bias(cover, vec4<f32>(-0.175, 0.235, 0.09, 0.15));
    let bias = select(deck_bias, cumulus, layer.w == 1.0);
    if (flat) {
        // Stable layers grow laterally. Keep coherent openings in a broken
        // sheet and low relief on the inversion bounding a solid overcast.
        let sheet = smoothstep(0.68, 0.97, layer.x);
        let humidity = 0.73 * group + mix(0.64, 0.28, sheet) * growth;
        let foot = 0.32 * (1.0 - smoothstep(-0.02, 0.18, local_h));
        let head = inversion_height(local_h, sheet, layer.z - layer.y, width, column, billow);
        let cap = 0.52 * smoothstep(0.70, 1.02, head);
        return vec2<f32>(humidity + bias - foot - cap, head);
    }
    let cap = 0.54 * pow(max(local_h - 0.29, 0.0), 2.1);
    let foot = 0.36 * (1.0 - smoothstep(-0.025, 0.135, local_h));
    let profile = cap + foot + 0.24 * smoothstep(0.88, 1.02, local_h);
    return vec2<f32>(group + growth + bias - profile, local_h);
}

// Growing cumulus condenses across a narrower boundary than a sheet.
// Integrating over unresolved tufts broadens both profiles.
fn density_band(width: f32, convective: bool) -> vec2<f32> {
    let spread = 0.048 * smoothstep(8.0, 104.0, width);
    let band = select(vec2<f32>(0.004, 0.182), vec2<f32>(0.024, 0.099), convective);
    return band + vec2<f32>(-spread, spread);
}

fn refinement_support(shape: f32, boundary: f32, margin: f32) -> f32 {
    if (margin <= 0.0) { return 0.0; }
    return smoothstep(-margin, 0.0, shape - boundary);
}

fn condensate(h: f32) -> f32 {
    return mix(0.16, 1.0, smoothstep(0.0, 0.88, h));
}

// Peak extinction is a mass property. Only multiply it by the local
// condensate fraction here. The coverage already shaped the columns.
// Use this same profile for the eye, solar beam and ground shadows.
fn deck_extinction(peak: f32, h: f32, deck: vec2<f32>, band: vec2<f32>) -> f32 {
    let edge = smoothstep(0.0, 0.055, deck.y) * (1.0 - smoothstep(0.92, 1.0, deck.y));
    let density = smoothstep(band.x, band.y, deck.x);
    return peak * condensate(h) * density * edge;
}

// Fractional radii of maximum winds. The deep convection clears the
// central core, but shallow clouds can survive below the inversion.
// Match TropicalCyclone::eye_coverage in sim-weather.
const CLEAR_EYE: f32 = 0.48;
const EYE_MIX_END: f32 = 0.78;

// Sample in coordinates that follow the rotating feature.
fn undo_rotation(offset: vec2<f32>, angle: f32) -> vec2<f32> {
    return offset * cos(angle) + vec2<f32>(offset.y, -offset.x) * sin(angle);
}

// The warm boundary layer circulates with the centre below the subsidence
// inversion. A shallow cap follows local updrafts, leaving blue gaps and
// lower tops in dry pockets.
// Return extinction, relative height and sub-step support.
fn eye_cloud_sample(p: vec3<f32>, z: f32, width: f32, pad: f32) -> vec3<f32> {
    let low = u_atmo.field.eye_cloud;
    if (low.x <= 0.0 || z <= low.y || z >= low.z) { return vec3<f32>(0.0); }
    let eye = u_atmo.field.cyclone;
    let offset = p.xy - eye.xy;
    let x = length(offset) / eye.z;
    if (x >= EYE_MIX_END) { return vec3<f32>(0.0); }
    let cover = low.x * (1.0 - smoothstep(CLEAR_EYE, EYE_MIX_END, x));
    let h = (z - low.y) / (low.z - low.y);
    let spin = u_atmo.field.vortex.z * u_atmo.field.cyclone_flow.w / eye.z;
    let q = vec3<f32>(undo_rotation(offset, spin * u_atmo.observer_and_time.z), (z - low.y) * 0.84);
    let pocket = cloud_noise(vec3<f32>(q.xy, q.z * 0.25) / 16384.0);
    let cluster = q + (pocket.gba - vec3<f32>(0.48)) * 750.0;
    let cells = cloud_noise(cluster / 7680.0);
    let moisture = dot(pocket.rgb - vec3<f32>(0.35, 0.48, 0.48), vec3<f32>(0.44, 0.35, 0.20));
    let loft = dot(cells - vec4<f32>(0.35, 0.48, 0.48, 0.48), vec4<f32>(0.19, 0.35, 0.24, 0.15));
    let tuft = cloud_noise((cluster + cells.gba * 245.0) / 2048.0);
    let fine = dot(tuft.gba - vec3<f32>(0.48), vec3<f32>(0.185, 0.113, 0.066));
    let boil = loft + fine * (1.0 - smoothstep(40.0, 132.0, width));
    let cap = 0.69 + 0.73 * moisture + 0.73 * boil;
    let top = smoothstep(cap - 0.25, cap + 0.12, h);
    let foot = 1.0 - smoothstep(-0.04, 0.22, h);
    let bias = coverage_bias(cover, vec4<f32>(0.028, 0.167, 0.044, 0.146));
    let mixed = bias + 0.88 * moisture + 0.63 * boil;
    let deck = vec2<f32>(mixed - 0.55 * top - 0.47 * foot, h);
    let band = density_band(width, true);
    let sigma = deck_extinction(low.w, h, deck, band) * smoothstep(0.0, 0.22, cover);
    let support = refinement_support(deck.x, band.x, pad);
    return vec3<f32>(sigma, h, support);
}

// Rotating eyewall tilted outwards with height. A double spiral winds in
// toward the moving centre, breaking into individual cells in the outer bands.
fn cyclone_shape(p: vec3<f32>, height: f32) -> vec2<f32> {
    let eye = u_atmo.field.cyclone;
    let storm = u_atmo.field.vortex;
    let offset = p.xy - eye.xy;
    let r = length(offset);
    let h = (height - storm.w) / max(storm.x - storm.w, 1.0);
    let x = r / eye.z;
    if (h < 0.0 || h > 1.0 || x < CLEAR_EYE || r > eye.w) {
        return vec2<f32>(-1.0, 0.0);
    }
    let peak_spin = storm.z * u_atmo.field.cyclone_flow.w / eye.z;
    let pattern_spin = 0.18 * peak_spin;
    // The spiral is a long-lived pattern. Individual towers travel
    // through it with the faster core winds. Rotating the pattern by
    // the local angular velocity would wind it ever tighter with time.
    // The upper wall shears rapidly. Ease the turn near the tops of
    // the outer bands or the sloping columns draw long concentric arcs.
    let wall_turn = h * (0.30 + 0.27 * h * h);
    let band_turn = 0.22 + 0.32 * h * (2.0 - h);
    let tilt = mix(wall_turn, band_turn, smoothstep(1.20, 2.50, x));
    let angle = pattern_spin * u_atmo.observer_and_time.z + storm.z * tilt;
    let q = vec3<f32>(undo_rotation(offset, angle), height * 0.63);
    // Shear and moisture vary across the circulation. Perturb entire
    // columns so the gaps in the outer cloud shield persist at altitude.
    let humidity = cloud_noise(vec3<f32>(q.xy, q.z * 0.18) / 65536.0);
    let moisture = dot(humidity.rg - vec2<f32>(0.34, 0.48), vec2<f32>(0.82, 0.50));
    // Trade one generation of cells for the next over three minutes.
    // A smooth cross-fade bounds differential rotation at every radius.
    let lifetime = 180.0;
    let age = fract(u_atmo.observer_and_time.z / lifetime + vec2<f32>(0.5, 0.0)) - 0.5;
    let drift = age * lifetime * (peak_spin / max(1.0, x * x) - pattern_spin);
    let a = vec3<f32>(undo_rotation(q.xy, drift.x), q.z);
    let b = vec3<f32>(undo_rotation(q.xy, drift.y), q.z);
    let weight = smoothstep(0.0, 0.5, abs(age.x));
    let offset_n = 1950.0 * humidity.gba;
    let n = mix(cloud_noise((a + offset_n) / 20480.0), cloud_noise((b + offset_n) / 20480.0), weight);
    let offset_b = 540.0 * n.gba;
    let billows = mix(cloud_noise((a + offset_b) / 4096.0), cloud_noise((b + offset_b) / 4096.0), weight);
    // Keep angular harmonics integral across the atan2 branch cut.
    let theta = (atan2(offset.y, offset.x) - angle) * storm.z;
    let spiral = theta + 3.4 * log(max(0.5, x));
    let shear = sin(theta + 0.55) + 0.41 * cos(2.0 * theta + 1.45);
    let humid = moisture + 0.13 * shear;
    let warp = (n.r - 0.32) * 1.39 + 1.26 * moisture;
    let phase = spiral + 0.23 * sin(theta - 0.5) + warp;
    let primary = smoothstep(-0.23, 0.96, sin(phase));
    let secondary = smoothstep(0.08, 0.93, -sin(phase + 0.72 * sin(spiral)));
    let inflow = 0.5 + 0.5 * sin(spiral * 5.0 + 2.74 * moisture + 0.66 * n.g);
    let bands = max(primary, 0.77 * secondary) * (0.81 + 0.25 * inflow);
    // Moist sectors build discrete turrets. The slope increases with
    // height as the rising air turns outward under the tropopause.
    let cloud_top = smoothstep(0.42, 0.88, h);
    let burst = smoothstep(-0.20, 0.23, humid + 0.14 * sin(3.0 * theta + 0.61 * shear));
    let activity = mix(1.0, burst, 1.0 - smoothstep(1.12, 1.58, x));
    let plume = smoothstep(0.15, 0.80, n.g + 0.33 * n.b - 0.13);
    let turrets = (0.5 - plume) * 0.24 + (0.47 - billows.g) * 0.095 + 0.043 * sin(5.0 * spiral);
    let rim = 0.664 + 0.245 * h * h + 0.257 * h - 0.13 * humid
        + mix(1.0, 0.22, cloud_top) * turrets * mix(0.40, 1.12, activity);
    let wall_width = 0.5 * humid + 0.23 * primary + 0.094 * sin(3.0 * spiral + warp);
    let wall = smoothstep(rim - 0.12, rim + 0.10, x) * (1.0 - smoothstep(1.15, 1.87, x - wall_width));
    let radius = r / eye.w;
    let outer = smoothstep(1.0, 1.59, x) * (1.0 - smoothstep(0.43, 1.02, radius));
    // Strong ascent in the eyewall and at the heads of feeder bands.
    // Leave dry slots under the spreading upper outflow.
    let lift = max(wall, bands * (1.0 - 0.56 * radius));
    let irregular = 0.22 * (n.b - 0.46) + 0.29 * humid;
    let top = 0.49 + 0.44 * lift + irregular * (1.0 - 0.62 * wall) - 0.10 * wall * (1.0 - activity);
    let local_h = column_height(h, 1.8 * (humidity.g - 0.48) + 1.1 * (billows.b - 0.47));
    let cap = 1.0 - smoothstep(top - 0.26, top + 0.05, local_h);
    let profile = smoothstep(0.0, 0.045, local_h) * cap;
    let cores = (0.65 + 0.21 * humid) * wall + outer * (0.62 * bands + 0.61 * moisture + 0.08 * shear);
    let texture_term = dot(n.rgb - vec3<f32>(0.32, 0.46, 0.46), vec3<f32>(0.24, 0.23, 0.13))
        + 0.24 * (billows.g - 0.47) + 0.14 * (billows.b - 0.47);
    let boundary = 0.65 * (1.0 - smoothstep(rim - 0.17, rim, x))
        + 0.38 * smoothstep(0.81, 1.0, radius) + 0.36 * smoothstep(0.94, 1.0, local_h)
        + 0.26 * (1.0 - bands) * (1.0 - wall);
    var shape = cores * profile + texture_term * mix(0.48, 1.0, activity) - 0.27 - boundary
        - 0.62 * (1.0 - smoothstep(CLEAR_EYE, 0.62, x));
    if (h <= 0.5 || (h <= 0.61 && x >= 2.30)) { return vec2<f32>(shape, h); }
    // Stretch the ice along the outflow. Both the inner veil and the
    // feeder bands follow this sheared, continuous Cartesian field.
    let jet = undo_rotation(q.xy, storm.z * log(x));
    let streak = cloud_noise(vec3<f32>(jet / 24600.0, 0.40 * h) + humidity.gba * 0.14);
    if (x > 1.05 && h > 0.61) {
        let arm = theta + 2.67 * log(x) + 0.23 + 0.74 * moisture + 0.38 * sin(spiral + 1.3);
        let level = 0.95 - 0.19 * radius + 0.15 * humid + 0.073 * (streak.r - 0.39);
        let veil = smoothstep(0.61, 0.71, h) * (1.0 - smoothstep(level - 0.08, level + 0.07, h));
        // The dense ice shield reaches farther above moist feeder bands.
        let inflow_moisture = smoothstep(-0.12, 0.32, humid + 0.40 * sin(arm));
        let apron = (1.0 - smoothstep(0.42 + 0.25 * inflow_moisture, 1.01, radius)) * smoothstep(1.05, 1.56, x);
        let inner = 1.0 - smoothstep(1.44, 2.85, x - 0.31 * humid);
        let wisps = 0.16 + 0.17 * sin(arm) + 0.39 * streak.r + 0.25 * streak.g
            + 0.58 * inner + 0.32 * humid + 0.09 * sin(4.0 * arm + warp) + 0.12 * shear;
        shape = max(shape, veil * apron * wisps + texture_term * 0.18 + 0.08 * humid - 0.42);
    }
    // Shield the upper wall with a smoother layer of ice, allowing
    // individual updrafts in the active sectors to break through it.
    if (x < 2.30) {
        let granular = mix(0.33, 1.0, activity) * smoothstep(0.68, 0.92, h);
        let fringe = smoothstep(1.19, 1.95, x - 0.20 * humid - 0.16 * (streak.g - 0.48));
        let shelf = 0.936 - 0.12 * abs(1.27 - x) + 0.11 * humid
            + 0.14 * (humidity.g - 0.48) + 0.065 * (streak.b - 0.48);
        let y = x - 0.65 * h + 0.03 * sin(3.0 * theta) + 0.11 * moisture + 0.076 * (humidity.b - 0.48);
        let radial = smoothstep(0.36, 0.535, y + 0.039 * (streak.g - 0.48));
        let head = 1.0 - smoothstep(shelf - 0.082, shelf + 0.032, h);
        let veil = smoothstep(0.50, 0.70, h) * head * radial * (1.0 - fringe);
        let folds = 0.30 * (streak.g - 0.48) + 0.11 * (streak.b - 0.48);
        let texture_ice = mix(0.22, 1.6, granular) * texture_term + 0.33 * (humidity.g - 0.48) + folds;
        let ice = (0.65 + texture_ice) * veil - 0.242;
        shape = max(shape, ice);
    }
    return vec2<f32>(shape, h);
}

fn tower_shape(p: vec3<f32>, height: f32, cell: Cell) -> vec2<f32> {
    let h = (height - cell.position.z) / max(cell.position.w - cell.position.z, 1.0);
    let core = p.xy - cell.position.xy;
    let radius = max(1.0, cell.radii.x);
    let extent = max(1.0, cell.radii.y);
    let shear = cell.flow.xy;
    if (h > 1.0 || height < 0.0 || dot(core, core) > 4.0 * extent * extent) {
        return vec2<f32>(-1.0, 0.0);
    }

    // Tilt the updraft into the outflow. Slow vertical variation in the
    // moisture field keeps the turrets attached to the common cloud base.
    let axis = shear * (radius * 0.09 * smoothstep(0.04, 0.82, h));
    let q = core - axis;
    let moisture = cloud_noise(vec3<f32>(q, height * 0.24) / 24576.0);
    let warp = vec3<f32>(q, height * 1.02) + 1240.0 * (moisture.gba - vec3<f32>(0.48));
    let n = cloud_noise(warp / 8192.0);
    let lobes = cloud_noise((warp + 440.0 * n.gba) / 3072.0);
    let growth = 0.42 * (moisture.g - 0.47) + 0.30 * (moisture.r - 0.34);
    let bumps = (n.g - 0.47) * 0.32 + (n.r - 0.31) * 0.26 + (lobes.g - 0.47) * 0.21;
    let r = length(q) / radius;
    let rise = 1.0 - smoothstep(0.05, 0.95, r);
    let overshoot = 0.76 + 0.171 * rise + 0.071 * (n.g - 0.47);
    let stem = 0.55 * (1.15 - r) + 0.63 * growth - 0.16 * smoothstep(0.22, 0.73, h)
        - 0.68 * smoothstep(overshoot - 0.09, overshoot + 0.06, h);
    // Lower flanking towers feed the stem. The windward face grows
    // higher than the turrets beneath the spreading outflow.
    let downwind = dot(q, shear) / radius;
    let shoulder = 0.54 - 0.19 * r + 0.94 * growth - 0.16 * downwind;
    let turret = 0.41 * (1.52 - r) + growth - 0.55 * smoothstep(shoulder, shoulder + 0.20, h);
    let lid = smoothstep(0.905, 1.0, h);
    let crest = 0.42 * (1.16 - length(q + 0.63 * radius * shear) / radius)
        - 0.56 * smoothstep(0.67 + 0.37 * growth, 0.94 + 0.13 * growth, h);
    let base = max(stem, max(turret, crest)) + bumps - 0.58 * lid;
    if (h < 0.36) { return vec2<f32>(base, h); }

    // An ice canopy spreads laterally beneath the stable tropopause. Its
    // underside slopes up from the core, its downwind tip thins to fibres.
    let offset = core - shear * (extent * 0.57);
    let along = dot(offset, shear);
    let fan = length(offset * 1.15 - 0.19 * along * shear) / extent;
    let ice = cloud_noise(vec3<f32>(offset - 0.72 * along * shear, height * 2.0) / 8192.0);
    let level = 0.878 + 0.044 * (ice.r - 0.35) + 0.033 * (n.g - 0.48);
    let bottom = 0.50 + 0.26 * smoothstep(0.55, 2.36, r) + 0.10 * (ice.g - 0.48) + 0.05 * (n.r - 0.35);
    let veil = smoothstep(bottom - 0.02, bottom + 0.10, h) * (1.0 - smoothstep(level - 0.07, level + 0.02, h));
    let spread = 1.0 - smoothstep(0.57, 1.21, fan);
    let anvil = veil * (0.55 * spread + 0.20 * (ice.b - 0.47) + 0.34 * bumps) - 0.186;
    return vec2<f32>(max(base, anvil), h);
}

fn field_shadow(p: vec3<f32>, direction: vec3<f32>) -> f32 {
    if (direction.z < 0.01 || u_atmo.field.up.w < 0.5) {
        return 1.0;
    }
    let h0 = cloud_height(p);
    var optical = 0.0;
    let slope = max(0.05, direction.z);
    for (var i = 0u; i < u32(u_atmo.field.east.w); i++) {
        let layer = u_atmo.field.decks[i];
        if (h0 >= layer.z) { continue; }
        for (var k = 0u; k < 3u; k++) {
            let h = 0.18 + f32(k) * 0.24;
            let range = (mix(layer.y, layer.z, h) - h0) / slope;
            if (range <= 0.0 || range > 90000.0) { continue; }
            let pos = p + direction * range;
            let q = deck_coordinate(pos, layer, h);
            let deck = deck_shape(q, pos, layer, h, 104.0);
            let band = density_band(104.0, layer.w > 0.5);
            let sigma = deck_extinction(u_atmo.field.extinction[i], h, deck, band);
            // A single column sample represents a broad slab. Bound its
            // contribution where it cannot resolve gaps in the shadow.
            let depth = sigma * (layer.z - layer.y) / (3.0 * slope);
            optical += depth / (1.0 + 0.5 * depth);
        }
    }
    if (u_atmo.field.vortex.x > 0.0) {
        let low = u_atmo.field.eye_cloud;
        let middle = mix(low.y, low.z, 0.45);
        if (low.x > 0.0 && middle > h0) {
            let pos = p + direction * ((middle - h0) / slope);
            let depth = eye_cloud_sample(pos, middle, 104.0, 0.0).x * (low.z - low.y) / slope;
            optical += depth / (1.0 + 0.3 * depth);
        }
        for (var j = 0u; j < 3u; j++) {
            let storm = u_atmo.field.vortex;
            let z = mix(storm.w, storm.x, 0.17 + 0.28 * f32(j));
            if (z <= h0) { continue; }
            let pos = p + direction * ((z - h0) / slope);
            optical += 2.0 * smoothstep(-0.12, 0.08, cyclone_shape(pos, z).x);
        }
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        let z = mix(cell.position.z, cell.position.w, 0.62);
        if (z <= h0) { continue; }
        let pos = p + direction * ((z - h0) / slope);
        optical += 4.0 * smoothstep(-0.15, 0.12, tower_shape(pos, z, cell).x);
    }
    return exp(-optical);
}
