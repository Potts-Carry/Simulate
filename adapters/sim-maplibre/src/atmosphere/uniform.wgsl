// One ABI for atmosphere, sky, volume integration, compositing and water.
// Paired with AtmosphereUniformGpu and CloudFieldGpu in Rust.
struct Cell {
    position: vec4<f32>, // EN centre, cloud base and top in metres MSL
    radii: vec4<f32>,    // core, anvil, column precipitation and lightning
    flow: vec4<f32>,     // EN shear direction and EN translation (m/s)
};

struct CloudField {
    origin: vec4<f32>,  // wrapped globe-space origin, temporal sample index
    east: vec4<f32>,    // globe basis, deck count
    north: vec4<f32>,   // globe basis, cell count
    up: vec4<f32>,      // globe basis, has atmospheric volume
    state: vec4<f32>,   // dt, physical precip, cirrus base and top
    decks: array<vec4<f32>, 4>, // fraction, base, top, genus
    cyclone: vec4<f32>, // EN eye centre, radius of max winds, outer radius
    vortex: vec4<f32>,  // top (0 when inactive), intensity, spin, base
    cyclone_flow: vec4<f32>, // EN translation (m/s), Holland B, peak wind (m/s)
    cells: array<Cell, 2>,
    sampling: vec4<u32>, // ray dimensions, valid frame count, interleaved rays
    extinction: vec4<f32>, // peak liquid-equivalent extinction per deck (1/m)
    eye_cloud: vec4<f32>, // central cover, base, top, peak extinction (1/m)
    cumulus: vec4<f32>, // index of the deck in the cumulus table, or -1
    cumulus_east: vec4<f32>, // EN and up to metres east of the corner of the table
    cumulus_north: vec4<f32>,
};

struct AtmosphereUniform {
    curr_clip_from_enu: mat4x4<f32>,
    inv_clip_from_anchor_enu: mat4x4<f32>,
    prev_clip_from_curr_enu: mat4x4<f32>,
    sun_dir_and_vis: vec4<f32>,
    moon_dir_and_vis: vec4<f32>,
    observer_and_time: vec4<f32>,
    cloud_params: vec4<f32>, // deck cover, base, top, local storm occupancy
    weather_params: vec4<f32>,
    wind_and_post: vec4<f32>,
    viewport_and_flags: vec4<f32>,
    cam_vel_and_quality: vec4<f32>,
    field: CloudField,
    surface_grid: vec4<f32>, // land-cover UV at eye and EN metres to UV
    maplibre_twilight: vec4<f32>, // night_end_sin, day_start_sin, night_brightness, sun_active
    eye: vec4<f32>, // share of the way to the metered exposure this frame, number of the current lightning flash, 1 when the camera sits in the aircraft
    ground_grid: vec4<f32>, // ground tile at the eye, tiles per metre east and north
    shade_tables: array<vec4<f32>, 2>, // wide and near mountain shade: place of the eye, tables per metre, base height
    shade_map: vec4<f32>, // growth of the map's scale to the north per metre, 1 when there are tables
};

// At visibility below about 5.3 km distant cloud, ground and sky must
// approach the same airlight in the gaps between the decks.
const MIST_EXTINCTION: f32 = 0.00074;

// Dense, shallow, non-precipitating low stratus often bounds a surface
// fog bank. Release the excess haze through the inversion rather than
// applying the reported runway visibility above the cloud tops.
fn fog_bank(cloud: vec4<f32>, weather: vec4<f32>) -> f32 {
    let shallow = 1.0 - smoothstep(550.0, 1250.0, cloud.z - cloud.y);
    let dense = smoothstep(0.00065, 0.0024, weather.z) * smoothstep(0.76, 0.97, cloud.x);
    return dense * shallow * (1.0 - smoothstep(0.06, 0.42, weather.w));
}

fn eye_haze(altitude: f32, cloud: vec4<f32>, weather: vec4<f32>) -> f32 {
    let top = cloud.z;
    let mix_depth = clamp(0.21 * (top - cloud.y), 30.0, 125.0);
    let fog = 1.0 - smoothstep(top - 1.35 * mix_depth, top + 0.55 * mix_depth, altitude);
    // Some aerosol remains aloft after the liquid drops have evaporated.
    let above = 0.000063 + 0.00016 * exp(-max(altitude - top, 0.0) / 220.0);
    let clear = (1.0 - fog * fog * fog) * fog_bank(cloud, weather);
    return mix(weather.z, min(weather.z, above), clear);
}

fn fog_at_eye() -> f32 {
    return eye_haze(u_atmo.observer_and_time.x, u_atmo.cloud_params, u_atmo.weather_params);
}

fn mist_weight() -> f32 {
    return smoothstep(0.00012, MIST_EXTINCTION, fog_at_eye());
}

// Reported visibility describes the surface. Above cloud base reduce
// excess extinction over one aerosol scale height (1.2 km). Both passes
// must agree about which samples still contain visible cloud detail.
fn cloud_haze(mist: f32) -> f32 {
    let ext = fog_at_eye() * mix(0.52, 1.0, mist);
    let above = max(0.0, u_atmo.observer_and_time.x - u_atmo.cloud_params.y);
    let excess = max(0.0, ext - 0.00004);
    return clamp(ext - excess * mist * (1.0 - exp(-above / 1200.0)), 0.000027, 0.0016);
}

// Consecutive rows and frames choose opposite columns. Store the other
// parity after the primary one. An odd row width changes the split by one.
struct CloudRow {
    parity: i32,
    split: i32,
};

fn row_layout(width: i32, y: i32, frame: i32) -> CloudRow {
    let parity = (y + frame) & 1;
    return CloudRow(parity, (width + 1 - parity) / 2);
}

fn cloud_row(y: i32) -> CloudRow {
    return row_layout(i32(u_atmo.field.sampling.x), y, i32(u_atmo.field.origin.w));
}

fn screen_column(packed: i32, row: CloudRow) -> i32 {
    let extra = packed >= row.split;
    return 2 * (packed - select(0, row.split, extra)) + (row.parity ^ i32(extra));
}

fn packed_column(x: i32, row: CloudRow) -> i32 {
    return x / 2 + select(0, row.split, (x & 1) != row.parity);
}

// Even steps over the unit square that never repeat.
fn ray_shift(turn: u32) -> vec2<f32> {
    return fract(vec2<f32>(0.75487767, 0.56984029) * f32(turn)) - 0.5;
}

// Shift the rays inside their texel from frame to frame, so the history gathers detail
// between them. Both columns of the interleaved pattern visit every offset.
fn ray_offset() -> vec2<f32> {
    if (u_atmo.field.sampling.w == 0u || u_atmo.cam_vel_and_quality.w < 0.5) { return vec2<f32>(0.0); }
    return ray_shift(u32(u_atmo.field.origin.w) >> 1u);
}

// Both reconstruction passes should ignore a terrain silhouette behind
// opaque cloud. A single visible tap can belong to a wing or cockpit edge.
fn cloud_edge_weight(max_transmittance: f32) -> f32 {
    return smoothstep(0.0, 0.18, max_transmittance);
}

fn in_cloud_factor(h_obs_m: f32) -> f32 {
    let base_m = u_atmo.cloud_params.y;
    let top_m = u_atmo.cloud_params.z;
    let cover = u_atmo.cloud_params.x;
    let deck = smoothstep(base_m - 45.0, base_m + 85.0, h_obs_m)
        * (1.0 - smoothstep(top_m - 85.0, top_m + 35.0, h_obs_m))
        * smoothstep(0.89, 1.0, cover);
    return max(deck, smoothstep(0.68, 0.92, u_atmo.cloud_params.w));
}
