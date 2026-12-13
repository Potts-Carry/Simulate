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
    sampling: vec4<u32>, // history dimensions, history valid, interleaved rays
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
};

// Consecutive rows and frames choose opposite columns. Store the other
// parity after the primary one. An odd row width changes the split by one.
fn cloud_parity(y: i32) -> i32 {
    return (y + i32(u_atmo.field.origin.w)) & 1;
}

fn cloud_split(y: i32) -> i32 {
    return (i32(u_atmo.field.sampling.x) + 1 - cloud_parity(y)) / 2;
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
