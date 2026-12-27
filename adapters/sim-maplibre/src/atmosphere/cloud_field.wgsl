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

// Fit the condensation threshold to sky opacity for the decks and
// to vertical column opacity below the inversion in a cyclone eye.
fn coverage_bias(cover: f32, fit: vec4<f32>) -> f32 {
    let x = 2.0 * cover - 1.0;
    let xx = x * x;
    return fit.x + x * (fit.y + xx * (fit.z + xx * xx * fit.w));
}

// Shape and local height share the same condensation level.
fn deck_shape(q: vec3<f32>, p: vec3<f32>, layer: vec4<f32>, h: f32, width: f32) -> vec2<f32> {
    let column = q - u_atmo.field.up.xyz * (h - 0.28) * (layer.z - layer.y) * 0.68;
    // Streets and larger groups follow the advected column.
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
    // Vigorous groups throw up large turrets beside others that stay small and ragged.
    let vigour = mix(0.70, 1.30, smoothstep(0.28, 0.68, cluster.g));
    let growth = vigour * dot(billow - vec4<f32>(0.35, 0.48, 0.48, 0.48), vec4<f32>(0.26, 0.44, 0.23, 0.13));
    let flat = layer.w < 0.5;
    let moisture = 2.2 * (cluster.g - 0.48) + 1.2 * (billow.b - 0.48);
    let local_h = column_height(h, moisture);
    var bias = coverage_bias(cover, select(vec4<f32>(-0.180, 0.262, 0.043, 0.138),
        vec4<f32>(-0.128, 0.172, 0.079, 0.051), flat));
    // Rain and layered decks reported as overcast have no gaps at all.
    if (layer.w != 1.0) { bias += 0.26 * smoothstep(0.95, 1.0, cover); }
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
    let cap = 0.55 * pow(max(local_h - 0.235, 0.0), 1.95)
        + 0.29 * max(0.0, local_h - 0.19) * clamp(0.09 - moisture, -0.67, 0.92);
    // A common condensation level with scud beneath damp parcels.
    let base = clamp(0.017 * moisture + 0.030 * (billow.a - 0.48), -0.026, 0.026);
    let foot = 0.60 * (1.0 - smoothstep(0.013, 0.086, local_h + base));
    let stem = 0.022 * (1.0 - smoothstep(0.18, 0.60, local_h));
    let profile = cap + foot - stem + 0.24 * smoothstep(0.88, 1.02, local_h);
    // Small billows grow on a larger body. On their own they would float as loose crumbs.
    let buds = vigour * dot(billow.ba - vec2<f32>(0.48), vec2<f32>(0.23, 0.13));
    let body = group + growth - buds + bias - profile;
    let grown = buds * select(1.0, smoothstep(-0.17, -0.02, body), buds > 0.0);
    return vec2<f32>(body + grown, local_h);
}

// Growing cumulus condenses across a narrower boundary than a sheet.
// Integrating over unresolved tufts broadens both profiles. Seen from
// nearby, the face of a parcel still rising is only metres deep.
fn density_band(width: f32, convective: bool) -> vec2<f32> {
    let spread = 0.048 * smoothstep(8.0, 104.0, width);
    let face = mix(0.004, 0.022, smoothstep(4.0, 40.0, width));
    let band = select(vec2<f32>(0.004, 0.182), vec2<f32>(0.061 - face, 0.061 + face), convective);
    return band + vec2<f32>(-spread, spread);
}

fn refinement_support(shape: f32, boundary: f32, margin: f32) -> f32 {
    if (margin <= 0.0) { return 0.0; }
    return smoothstep(-margin, 0.0, shape - boundary);
}

// Water condenses in proportion to the climb above the base while the
// number of droplets stays the same, so extinction grows as its two-thirds
// power. Dry air mixes in on the way up, so it grows more slowly than that and levels off
// towards the top. The quick rise just above the base draws a flat, dark underside.
fn condensate(h: f32) -> f32 {
    return mix(0.12, 1.0, pow(clamp(h / 0.70, 0.0, 1.0), 0.5));
}

// Filaments that break away from a rising parcel mix with drier air. Thin them out by
// their distance from the resolved, uneroded mass. Leave room for the buds that swell out
// of it. A limit at its surface lets detail dig pits but never form a bud.
fn mixing_fraction(shape: f32, kind: f32) -> f32 {
    return select(1.0, 0.026 + 0.974 * smoothstep(-0.14, -0.06, shape), kind > 0.5);
}

// The column shape already accounts for cover. Scale peak extinction
// by condensate alone for view, solar and ground shadow rays.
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

const ICE_EXTINCTION: f32 = 0.00031;

// Extinction per metre decreases as the rising core glaciates.
fn eyewall_extinction(h: f32) -> f32 {
    return mix(0.013, 0.0056, smoothstep(0.45, 0.86, h));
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
    // The mixing layer is shallow under the subsidence inversion.
    // Cluster moist parcels before adding overturning at the cap. Fine
    // turbulence should break the rim of a parcel, not form a second deck.
    let column = vec3<f32>(q.xy, q.z * 0.36);
    let cluster = column + (pocket.gba - vec3<f32>(0.48)) * 790.0;
    let cells = cloud_noise(cluster / 9300.0);
    let moisture = dot(pocket.rgb - vec3<f32>(0.35, 0.48, 0.48), vec3<f32>(0.43, 0.25, 0.16));
    let loft = dot(cells - vec4<f32>(0.35, 0.48, 0.48, 0.48), vec4<f32>(0.23, 0.31, 0.22, 0.13));
    let buoyancy = 0.83 * moisture + 0.59 * loft;
    let cap = 0.512 + 0.35 * smoothstep(-0.227, 0.311, buoyancy) + 0.215 * loft;
    let top = smoothstep(cap - 0.19, cap + 0.215, h);
    let foot = 1.0 - smoothstep(-0.04, 0.24, h);
    let bias = coverage_bias(cover, vec4<f32>(0.0306, 0.141, 0.031, 0.154));
    var mixed = bias + buoyancy;
    if (width < 168.0) {
        let eddy = q + (cells.bag - vec3<f32>(0.48)) * 282.0;
        let tuft = cloud_noise(eddy.yzx / 4110.0);
        let fine = dot(tuft - vec4<f32>(0.35, 0.48, 0.48, 0.48), vec4<f32>(0.31, 0.295, 0.173, 0.105));
        mixed += 0.445 * fine * (1.0 - smoothstep(51.0, 168.0, width));
        if (width < 44.0) {
            let fray = cloud_noise((q.zxy + tuft.bga * 127.0) / 807.0);
            let folds = dot(fray - vec4<f32>(0.35, 0.48, 0.48, 0.48), vec4<f32>(0.16, 0.183, 0.118, 0.065));
            mixed += 0.43 * folds * (1.0 - smoothstep(9.0, 44.0, width));
        }
    }
    let deck = vec2<f32>(mixed - 0.81 * top - 0.46 * foot, h);
    let band = density_band(width, true) + vec2<f32>(-0.008, 0.055);
    let sigma = deck_extinction(low.w, h, deck, band) * smoothstep(0.0, 0.22, cover);
    let support = refinement_support(deck.x, band.x, pad);
    return vec3<f32>(sigma, h, support);
}

// Fixed storm coordinates shared by deep cells and the upper ice shield.
struct CycloneAir {
    q: vec3<f32>,
    humidity: vec4<f32>,
    cells: vec4<f32>,
    billows: vec4<f32>,
    theta: f32,
    spiral: f32,
    moisture: f32,
    shear: f32,
    humid: f32,
    warp: f32,
};

fn cyclone_air(offset: vec2<f32>, x: f32, h: f32, height: f32) -> CycloneAir {
    let eye = u_atmo.field.cyclone;
    let storm = u_atmo.field.vortex;
    let peak_spin = storm.z * u_atmo.field.cyclone_flow.w / eye.z;
    let pattern_spin = 0.18 * peak_spin;
    // The spiral is a long-lived pattern. Individual towers travel
    // through it with the faster core winds. Rotating the pattern by
    // the local angular velocity would wind it ever tighter with time.
    // Bound the lateral displacement of an outer tower. A fixed angular
    // shear stretches distant cores into long concentric arcs, and a strong
    // one lays the towers of a band over until they look smeared.
    let wall_turn = h * (0.20 + 0.22 * h * h);
    let band_turn = 0.30 + (0.16 / max(1.98, x)) * h * h;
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
    let offset_b = 700.0 * n.gba + 470.0 * humidity.gba;
    let aspect = vec3<f32>(0.96, 0.96, 1.62);
    let billows = mix(cloud_noise((aspect * a + offset_b) / 5160.0),
        cloud_noise((aspect * b + offset_b) / 5160.0), weight);
    // Keep angular harmonics integral across the atan2 branch cut.
    let theta = (atan2(offset.y, offset.x) - angle) * storm.z;
    let spiral = theta + 3.4 * log(max(0.5, x));
    let shear = sin(theta + 0.55) + 0.41 * cos(2.0 * theta + 1.45);
    let humid = moisture + 0.13 * shear;
    let warp = (n.r - 0.32) * 1.39 + 1.26 * moisture;
    return CycloneAir(q, humidity, n, billows, theta, spiral, moisture, shear, humid, warp);
}

// Rotating eyewall tilted outwards with height. A double spiral winds in
// toward the moving centre, breaking into individual cells in the outer bands.
fn cyclone_shape(p: vec3<f32>, height: f32) -> vec3<f32> {
    let eye = u_atmo.field.cyclone;
    let storm = u_atmo.field.vortex;
    let offset = p.xy - eye.xy;
    let r = length(offset);
    let h = (height - storm.w) / max(storm.x - storm.w, 1.0);
    let x = r / eye.z;
    if (h < 0.0 || h > 1.0 || x < CLEAR_EYE || r > eye.w) {
        return vec3<f32>(-1.0, 0.0, 0.0);
    }
    let air = cyclone_air(offset, x, h, height);
    let n = air.cells;
    let humidity = air.humidity;
    let billows = air.billows;
    let theta = air.theta;
    let spiral = air.spiral;
    let moisture = air.moisture;
    let shear = air.shear;
    let humid = air.humid;
    let warp = air.warp;
    let phase = spiral + 0.23 * sin(theta - 0.5) + warp + 0.36 * smoothstep(2.0, 4.7, x);
    let primary = smoothstep(-0.23, 0.96, sin(phase));
    let secondary = smoothstep(0.08, 0.93, -sin(phase + 0.72 * sin(spiral)));
    let inflow = 0.5 + 0.5 * sin(spiral * 5.0 + 2.74 * moisture + 0.66 * n.g);
    let bands = max(primary, 0.77 * secondary) * (0.81 + 0.25 * inflow);
    // Moist sectors build discrete turrets. The slope increases with
    // height as the rising air turns outward under the tropopause.
    let cloud_top = smoothstep(0.42, 0.88, h);
    let burst = smoothstep(-0.20, 0.23, humid + 0.14 * sin(3.0 * theta + 0.61 * shear));
    let activity = mix(1.0, burst, 1.0 - smoothstep(1.12, 1.58, x));
    let plume = smoothstep(0.11, 0.81, n.g + 0.25 * n.b - 0.12);
    let turrets = (0.5 - plume) * 0.24 + (0.47 - billows.g) * 0.095 + 0.043 * sin(5.0 * spiral);
    let bend = (0.045 * sin(theta - 0.6) + 0.028 * sin(2.0 * theta + 0.4)
        + 0.26 * (humidity.b - 0.48)) * (0.48 + 0.52 * h);
    let rim = 0.627 + 0.20 * h * h + 0.318 * h - 0.16 * humid + bend
        + mix(0.75, 0.12, cloud_top) * turrets * mix(0.19, 1.05, activity);
    let wall_width = 0.5 * humid + 0.23 * primary + 0.094 * sin(3.0 * spiral + warp);
    let wall = smoothstep(rim - 0.12, rim + 0.10, x) * (1.0 - smoothstep(1.15, 1.87, x - wall_width));
    let radius = r / eye.w;
    let reach = clamp(0.734 + 0.155 * sin(phase) + 0.35 * moisture + 0.12 * shear, 0.51, 1.06);
    // On average the bands thin out between 0.62 and 0.94 of the outer radius, as the rain
    // does in `TropicalCyclone::band_strength`.
    let outer = smoothstep(1.0, 1.59, x)
        * (1.0 - smoothstep(reach - 0.114, min(reach + 0.206, 1.0), radius));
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
        + 0.177 * (billows.g - 0.47) + 0.08 * (billows.b - 0.47);
    let boundary = 0.65 * (1.0 - smoothstep(rim - 0.17, rim, x))
        + 0.38 * smoothstep(0.81, 1.0, radius) + 0.36 * smoothstep(0.94, 1.0, local_h)
        + 0.50 * (1.0 - bands) * (1.0 - wall);
    let depth = cores * profile + texture_term * mix(0.48, 1.0, activity) - 0.27 - boundary
        - 0.62 * (1.0 - smoothstep(CLEAR_EYE, 0.62, x));
    // The towers of an outer band are as thick inside as those of the wall. Fill them
    // within a short way of their edge, or the whole band stays a thin gauze.
    let shape = max(depth, depth * mix(1.0, 3.2, smoothstep(2.0, 3.2, x)));
    if (h <= 0.5 || (h <= 0.61 && x >= 2.30)) { return vec3<f32>(shape, h, 0.0); }
    return cyclone_outflow(air, x, h, radius, activity, bend, texture_term, shape, bands);
}

// Where to read the noise of the fine ice fibres, `x` eye radii from the centre. The shear of
// the outflow draws them out about three times. The broad sheets are drawn out much further,
// but fibres as small as these would then look like the blur of a camera that moved.
fn ice_fibres(q: vec2<f32>, x: f32, spin: f32) -> vec2<f32> {
    return 0.5 * undo_rotation(q, -spin * 1.2 * log(x));
}

// Return the dense boundary, fractional height and diffuse ice mass.
// A thin plume can extend beyond the strongly scattering inner wall.
fn cyclone_outflow(air: CycloneAir, x: f32, h: f32, radius: f32, activity: f32,
                   bend: f32, texture_term: f32, core: f32, bands: f32) -> vec3<f32> {
    // The outflow is fed by the bands. Ice lies thick and high over an arm and thins out over
    // the sinking air beside it, or the storm would look like a plain disc from orbit.
    let lane = 2.6 * (bands - 0.45) * smoothstep(1.15, 1.9, x);
    let storm = u_atmo.field.vortex;
    let q = air.q;
    let humidity = air.humidity;
    let n = air.cells;
    let theta = air.theta;
    let humid = air.humid;
    let shear = air.shear;
    let moisture = air.moisture;
    let billows = air.billows;
    var shape = core;
    // Sheets of ice wind out of the core and overlap. Each rises slowly and ends in a step.
    let coil = theta + 2.9 * log(x) + 0.7 * moisture;
    let turn = fract(coil * 2.0 / 6.2831853);
    let sheet = turn - smoothstep(0.55, 1.0, turn) - 0.45;
    let wave = sin(66.0 * theta + 9.0 * log(x) + 6.0 * humidity.g + 5.0 * n.g);
    let arcs = smoothstep(1.02, 1.5, x) * (0.16 * sheet + 0.006 * wave * smoothstep(0.40, 0.62, humidity.b));
    // Stretch the ice along the outflow. Both the inner veil and the
    // feeder bands follow this sheared, continuous Cartesian field.
    var crystal = 0.0;
    var combed = 0.0;
    let jet = undo_rotation(q.xy, storm.z * log(x));
    let streak = cloud_noise(vec3<f32>(jet / 24600.0, 0.40 * h) + humidity.gba * 0.14);
    if (x > 1.05 && h > 0.61) {
        let arm = theta + 2.67 * log(x) + 0.23 + 0.74 * moisture + 0.38 * sin(air.spiral + 1.3);
        let level = min(0.974, 0.95 + arcs + 0.05 * lane - 0.19 * radius + 0.15 * humid + 0.073 * (streak.r - 0.39));
        let veil = smoothstep(0.61, 0.71, h) * (1.0 - smoothstep(level - 0.08, level + 0.07, h));
        // The dense ice shield reaches farther above moist feeder bands.
        let inflow_moisture = smoothstep(-0.12, 0.32, humid + 0.40 * sin(arm));
        let apron = (1.0 - smoothstep(0.423 + 0.291 * inflow_moisture, 1.01, radius)) * smoothstep(1.05, 1.56, x);
        let inner = 1.0 - smoothstep(1.44, 2.85, x - 0.31 * humid);
        // Compress radial distances in noise space as ice flows outwards.
        // The weak linear term keeps neighbouring filaments distinct.
        let flow = undo_rotation(q.xy, -storm.z * 2.9 * log(x)) * (0.30 + 0.90 / x);
        let outrush = cloud_noise(vec3<f32>(flow / 10600.0, h * 0.69) + 0.118 * humidity.gba
            + 0.22 * (billows.gba - vec3<f32>(0.47)));
        // Fine fibres along the outflow, so the shield overhead is not one smooth sheet.
        // They lean and change with height. Upright ones would all point at the zenith.
        let lean = vec2<f32>(5200.0, 2100.0) * (h - 0.75);
        let comb = ice_fibres(q.xy, x, storm.z);
        let fibre = cloud_noise(vec3<f32>((comb + lean) / 3400.0, h * 8.0) + 0.35 * outrush.gba);
        // Grooves along the outflow in the top of the shield, as photos from orbit show them.
        combed = smoothstep(1.05, 1.35, x) * (0.6 * (outrush.g - 0.47) + 0.4 * (fibre.g - 0.47));
        let frayed = smoothstep(1.5, 2.6, x) * (0.42 * (fibre.g - 0.47) + 0.30 * (fibre.b - 0.47)
            + 0.36 * (outrush.b - 0.47));
        let closed = 0.45 * (1.0 - smoothstep(0.30, 0.75, radius));
        let wisps = 0.09 + closed + 0.22 * sin(arm) + 0.32 * streak.r + 0.26 * streak.g
            + 0.625 * inner + 0.410 * humid + 0.075 * sin(4.0 * arm + air.warp) + 0.11 * shear
            + 1.2 * sheet * smoothstep(1.4, 2.4, x) + frayed + 0.50 * lane;
        let strands = 0.57 * outrush.g + 0.48 * outrush.b + 0.36 * outrush.a + 0.23 * humidity.r
            + 0.26 * (fibre.g - 0.47) + 0.18 * (fibre.b - 0.47);
        let vapour = 0.108 * inner + 0.253 * sin(arm) - 0.142 * sin(theta - 0.54)
            + 0.346 * moisture + strands + 0.22 * lane;
        let high_ice = smoothstep(0.62, 0.74, h) * (1.0 - smoothstep(level - 0.016, min(level + 0.076, 1.0), h));
        let fade = (1.0 - smoothstep(0.391 + 0.245 * humid, 1.0, radius)) * smoothstep(1.07, 1.45, x);
        crystal = 1.97 * high_ice * fade * smoothstep(0.583, 1.163, vapour);
        shape = max(shape, veil * apron * wisps + texture_term * 0.18 + 0.08 * humid - 0.42);
    }
    // Moist updrafts lift patches of the ice shield. The same displacement
    // carries the wisps just beyond the dense rim as the storm rotates.
    if (x < 2.30) {
        // Billows show on the rim. Further out the ice has spread into a smooth sheet.
        let spread = smoothstep(0.95, 1.25, x);
        let granular = mix(0.33, 1.0, activity) * smoothstep(0.68, 0.92, h) * (1.0 - spread);
        let fringe = smoothstep(1.19, 1.95, x - 0.20 * humid - 0.16 * (streak.g - 0.48));
        let shelf = min(0.986, 0.936 + arcs + 0.05 * lane - 0.063 * abs(1.27 - x) + 0.057 * humid
            + 0.049 * (humidity.g - 0.48) + 0.021 * (streak.b - 0.48) + 0.03 * (billows.g - 0.48)
            + 0.12 * combed);
        let y = x - 0.588 * h - 0.036 * (1.0 - smoothstep(0.63, 0.90, h))
            + 0.014 * sin(3.0 * theta) + 0.064 * humid - 0.55 * bend
            + 0.032 * (humidity.b - 0.48) + 0.020 * (streak.b - 0.48);
        let ascent = mix(0.14, 1.10, smoothstep(0.235, 0.65, n.g + 0.22 * humid));
        let uplift = ascent * (1.0 - 0.7 * spread)
            * (0.048 * (billows.b - 0.48) + 0.027 * (billows.g - 0.48));
        let radial = smoothstep(0.286, 0.448, y + 0.014 * (streak.g - 0.48) + uplift);
        let head = 1.0 - smoothstep(shelf - 0.048, min(shelf + 0.032, 1.0), h);
        let veil = smoothstep(0.533, 0.751, h) * head * radial * (1.0 - fringe);
        let folds = 0.061 * (streak.g - 0.48) + 0.050 * (streak.b - 0.48);
        let texture_ice = mix(0.05, 0.60, granular) * texture_term + 0.33 * (humidity.g - 0.48) + folds;
        let ice = (0.605 + 0.40 * lane + texture_ice * mix(0.71, 1.0, fringe)) * veil - 0.238;
        // Windblown ice extends inwards beyond the dense edge. Its
        // optical depth decreases continuously towards the dry air.
        if (y < 0.57 && y > 0.13 && h > 0.58) {
            let sheet_h = h - 1.33 * x + 0.018 * shear + 0.027 * (humidity.b - 0.47)
                + 0.011 * (n.r - 0.33) + 0.016 * (streak.g - 0.48) + 0.015 * (billows.g - 0.5);
            let strand = cloud_noise(vec3<f32>(jet / 32100.0, 4.19 * sheet_h)
                + 0.086 * n.rgb + 0.042 * billows.rgb);
            let run = smoothstep(0.58, 0.755, h) * (1.0 - smoothstep(0.82, 0.941, h));
            let pennant = smoothstep(0.297, 0.371, y + 0.026 * (streak.g - 0.52)
                + 0.024 * humid + 1.18 * uplift);
            let ice_mass = 0.19 * strand.r + 0.36 * strand.g + 0.38 * strand.b
                + 0.24 * (billows.g - 0.48) + 0.18 * (streak.g - 0.5);
            let inner_edge = 1.0 - smoothstep(0.425, 0.57, y);
            crystal = 1.70 * run * pennant * inner_edge * smoothstep(0.318, 0.559, ice_mass);
        }
        shape = max(shape, ice);
    }
    return vec3<f32>(shape, h, crystal);
}

// Body of a storm made of noise: a solid updraft with younger towers behind it.
fn updraft_shape(q: vec2<f32>, h: f32, radius: f32, shear: vec2<f32>,
                 moisture: vec4<f32>, n: vec4<f32>, lobes: vec4<f32>) -> f32 {
    let growth = 0.42 * (moisture.g - 0.47) + 0.30 * (moisture.r - 0.34);
    // Lumps shape the surface of the towers. The updraft behind it stays solid.
    let bumps = (n.g - 0.47) * 0.34 + (n.r - 0.31) * 0.20 + (lobes.g - 0.47) * 0.23;
    let r = length(q) / radius;
    let rise = 1.0 - smoothstep(0.05, 0.95, r);
    let overshoot = 0.80 + 0.135 * rise + 0.071 * (n.g - 0.47);
    // The weather model counts most of the core radius as cloud, so stay close to it.
    let girth = 1.03 - 0.19 * smoothstep(0.02, 0.45, h) + 0.45 * growth;
    let stem = min(1.05 * (girth - r), 0.46) - 0.90 * smoothstep(overshoot - 0.07, overshoot + 0.05, h);
    // Younger towers climb in steps on the side the outflow leaves behind.
    let side = vec2<f32>(-shear.y, shear.x);
    let first = length(q + (0.86 * shear + 0.38 * side) * radius) / radius;
    let second = length(q + (1.08 * shear - 0.46 * side) * radius) / radius;
    let tops = vec2<f32>(0.50, 0.33) + 0.55 * growth;
    let turret = max(1.15 * (0.62 - first) - 0.90 * smoothstep(tops.x - 0.06, tops.x + 0.07, h),
        1.15 * (0.55 - second) - 0.90 * smoothstep(tops.y - 0.06, tops.y + 0.07, h));
    return max(stem, min(turret, 0.42)) + bumps - 0.58 * smoothstep(0.93, 1.0, h);
}

fn tower_shape(p: vec3<f32>, height: f32, cell: Cell, width: f32) -> vec2<f32> {
    let h = (height - cell.position.z) / max(cell.position.w - cell.position.z, 1.0);
    let core = p.xy - cell.position.xy;
    let radius = max(1.0, cell.radii.x);
    let extent = max(1.0, cell.radii.y);
    let shear = cell.flow.xy;
    if (h > 1.0 || height < 0.0 || dot(core, core) > 4.0 * extent * extent) {
        return vec2<f32>(-1.0, 0.0);
    }

    let side = vec2<f32>(-shear.y, shear.x);
    let simulated = h > 0.0 && has_storm_towers();
    // The towers end within two core radii, and the ice above starts at half the depth.
    if (simulated && h < 0.5 && dot(core, core) > 4.4 * radius * radius) {
        return vec2<f32>(-1.0, h);
    }

    // Tilt the updraft into the outflow. Slow vertical variation in the
    // moisture field keeps the turrets attached to the common cloud base.
    let axis = shear * (radius * 0.09 * smoothstep(0.04, 0.82, h));
    let q = core - axis;
    let r = length(q) / radius;
    // Behind the towers the updraft is solid, as the weather model has it.
    let depth = max(cell.position.w - cell.position.z, 1.0);
    let heart = min((mix(0.60, 0.22, h) - r) * radius, (0.80 - h) * depth);
    if (simulated && h < 0.5 && min(heart, h * depth) > STORM_SOLID_M + 400.0) {
        return vec2<f32>(0.5, h);
    }
    let offset = core - shear * (extent * 0.57);
    let along = dot(offset, shear);
    let fan = length(offset * 1.15 - 0.19 * along * shear) / extent;
    let flare = 1.0 - exp(-1.5 * max(r - 0.45, 0.0));
    // No noise moves the ice farther than this, and the towers end inside the core. The
    // clear air round the sheet needs no look at the textures.
    if (simulated && h >= 0.5) {
        let highest = 0.915 + 0.090 * (1.0 - smoothstep(0.0, 0.60, r));
        let lowest = mix(0.56, 0.800, flare) - 0.085;
        if (h > highest || (r > 2.1 && (h < lowest || fan > 1.62))) { return vec2<f32>(-0.6, h); }
    }
    let moisture = cloud_noise(vec3<f32>(q, height * 0.24) / 24576.0);
    let warp = vec3<f32>(q, height * 1.02) + 1240.0 * (moisture.gba - vec3<f32>(0.48));
    var base = -0.6;
    var n = vec4<f32>(0.47);
    var lobes = vec4<f32>(0.47);
    if (simulated) {
        let turn = radius * 0.0071;
        let storm = Storm(radius, depth, width, vec2<f32>(cos(turn), sin(turn)));
        // Slow waves bend the towers, so no two storms are copies.
        let bend = 0.10 * radius * (moisture.gb - vec2<f32>(0.48)) * smoothstep(0.0, 0.12, h);
        let solid = heart + 1500.0 * (moisture.r - 0.35);
        let at = vec2<f32>(dot(core, shear), dot(core, side)) + bend;
        // The ice reaches far beyond the towers.
        var inside = -600.0;
        if (dot(core, core) < 4.4 * radius * radius) { inside = storm_towers(at, height - cell.position.z, solid, storm); }
        base = inside / 1000.0 + 0.045;
        // Wide samples, as in a shadow, cannot show the bumps.
        if (h < 0.5 && (width > 150.0 || inside > STORM_SOLID_M || inside < -260.0)) {
            return vec2<f32>(base, h);
        }
        n = cloud_noise(warp / 5120.0);
        if (h >= 0.5) { lobes = n.gbar; }
        let bumps = (n.g - 0.47) * 0.36 + (n.r - 0.31) * 0.20;
        base += 0.24 * bumps * smoothstep(0.0, 0.05, h);
    } else {
        n = cloud_noise(warp / 8192.0);
        lobes = cloud_noise((warp + 440.0 * n.gba) / 3072.0);
        base = updraft_shape(q, h, radius, shear, moisture, n, lobes);
    }
    if (h < 0.5) { return vec2<f32>(base, h); }

    // An ice canopy spreads laterally beneath the stable tropopause. Its
    // underside slopes up from the core, its downwind tip thins to fibres.
    let ice = cloud_noise(vec3<f32>(offset - 0.72 * along * shear, height * 2.0) / 8192.0);
    // Fibres drawn out along the outflow. They lean with height, or they would stand upright.
    let combed = offset - 0.86 * along * shear + side * (0.6 * height);
    let fibre = cloud_noise(vec3<f32>(combed, height * 1.4) / 3072.0);
    // Broad tongues reach out where the outflow was strong.
    let tongues = 0.70 * (moisture.g - 0.47) + 0.14 * (n.b - 0.47) + 0.12 * (ice.g - 0.47);
    let ragged = 0.42 * (fibre.r - 0.33) + 0.36 * (fibre.g - 0.47) + 0.22 * (fibre.b - 0.47);
    let edge = fan + 0.62 * tongues + 0.16 * ragged;
    // The dome of the updraft pushes through the top of the shield.
    // `ConvectiveCell::cloud_top_m` in sim-weather gives the weather the same top.
    // Turrets of the updraft stand out of it, with gaps between them.
    let dome = 0.060 * (1.0 - smoothstep(0.0, 0.60, r)) * clamp(0.98 + 3.2 * (n.g - 0.48) + 1.6 * (n.b - 0.48), 0.2, 1.5);
    // Ripples and streaks roughen its upper side, which a low sun picks out.
    // Cells of every size, bent by the coarser ones: one size alone looks like a quilt.
    var level = 0.862 + dome + 0.034 * (ice.r - 0.35) + 0.018 * (n.g - 0.48) + 0.030 * ragged;
    // Farther from the surface than this the small ones change nothing.
    if (width < 260.0 && abs(h - level + 0.013) < 0.034) {
        let bent = vec3<f32>(combed, height * 1.4) + 520.0 * (n.gba - vec3<f32>(0.48)) + 300.0 * (fibre.gba - vec3<f32>(0.48));
        let small = cloud_noise(bent.yzx / 1536.0) - vec4<f32>(0.42, 0.48, 0.48, 0.48);
        level += (1.0 - smoothstep(90.0, 260.0, width)) * dot(small, vec4<f32>(0.020, 0.018, 0.012, 0.008));
    }
    // The underside flares out of the updraft and climbs to meet the top at the far edge.
    let bottom = mix(0.56, 0.800, flare) + 0.045 * smoothstep(0.35, 1.0, edge)
        + 0.050 * (ice.g - 0.48) + 0.034 * (lobes.g - 0.47) + 0.050 * ragged;
    let veil = smoothstep(bottom - 0.015, bottom + 0.055, h) * (1.0 - smoothstep(level - 0.022, level - 0.004, h));
    let spread = 1.0 - smoothstep(0.30, 1.02, edge);
    let strands = 0.75 * ragged * smoothstep(0.8, 1.6, r) * (1.0 - smoothstep(0.85, 1.20, edge));
    // Metres of clear air to the ice. The march looks for a hidden edge only near one.
    let gap = max(max(bottom - 0.015 - h, h - level + 0.004) * depth, (edge - 1.20) * extent);
    let anvil = veil * (0.62 * spread + strands) - 0.10 - min(0.001 * max(gap, 0.0), 0.5);
    return vec2<f32>(max(base, anvil), h);
}

// Beyond these distances a storm is scenery on the horizon and no longer part of the local sky.
const STORM_SKIRT_M: f32 = 60000.0;
const CELL_NEARBY_M: f32 = 95000.0;

// Top of the highest storm around the viewer in metres MSL, sinking to zero with distance.
fn storm_top_nearby() -> f32 {
    let eye = u_atmo.field.cyclone;
    let edge = eye.w + STORM_SKIRT_M;
    var top = u_atmo.field.vortex.x * (1.0 - smoothstep(edge, edge + STORM_SKIRT_M, length(eye.xy)));
    for (var i = 0u; i < min(2u, u32(u_atmo.field.north.w)); i++) {
        let at = u_atmo.field.cells[i].position;
        top = max(top, at.w * (1.0 - smoothstep(CELL_NEARBY_M, 1.5 * CELL_NEARBY_M, length(at.xy))));
    }
    return top;
}

// Shape and height of a layer, whichever way its clouds are made.
fn layer_shape(i: u32, p: vec3<f32>, layer: vec4<f32>, h: f32, width: f32) -> vec2<f32> {
    if (is_cumulus(i)) { return vec2<f32>(cumulus_shape(p, cloud_height(p) - layer.y, width).x, h); }
    return deck_shape(deck_coordinate(p, layer, h), p, layer, h, width);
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
        // Small cumulus fills only the foot of its layer, so look there more often.
        let slabs = select(3u, 5u, is_cumulus(i));
        for (var k = 0u; k < slabs; k++) {
            let near = (f32(k) + 0.5) / 5.0;
            let h = select(0.18 + f32(k) * 0.24, near * near, slabs == 5u);
            let part = select(1.0 / 3.0, 0.4 * near, slabs == 5u);
            let range = (mix(layer.y, layer.z, h) - h0) / slope;
            if (range <= 0.0 || range > 90000.0) { continue; }
            let pos = p + direction * range;
            let deck = layer_shape(i, pos, layer, h, 104.0);
            let band = density_band(104.0, layer.w > 0.5);
            let sigma = mixing_fraction(deck.x, layer.w)
                * deck_extinction(u_atmo.field.extinction[i], h, deck, band);
            // A single column sample represents a broad slab. Bound its
            // contribution where it cannot resolve gaps in the shadow.
            let depth = sigma * part * (layer.z - layer.y) / slope;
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
            let wall = cyclone_shape(pos, z);
            let ice = ICE_EXTINCTION * wall.z * (storm.x - storm.w) * 0.2 / slope;
            optical += storm.y * max(2.0 * smoothstep(-0.12, 0.08, wall.x), ice);
        }
    }
    for (var i = 0u; i < u32(u_atmo.field.north.w); i++) {
        let cell = u_atmo.field.cells[i];
        // At this height a slice of the storm shows both its core and its anvil.
        let z = mix(cell.position.z, cell.position.w, 0.82);
        if (z <= h0) { continue; }
        let pos = p + direction * ((z - h0) / slope);
        optical += 4.0 * smoothstep(-0.15, 0.12, tower_shape(pos, z, cell, 208.0).x);
    }
    return exp(-optical);
}
