// Measure the two occupancy mappings directly in the flight shader.
// The mean is a rendering proxy for cover, not a reported observation.
@group(0) @binding(12) var<storage, read_write> opacity: array<f32>;

fn scramble(id: u32) -> f32 {
    let state = id * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32((word >> 22u) ^ word) / 4294967296.0;
}

// Equal solid angles from ground level, with a different position in
// the 65,536 m noise period for each direction. Isolate sky fraction from
// the location of a particular hole in a scattered field.
fn sky_opacity(uv: vec2<f32>, id: u32) -> f32 {
    let layer = u_atmo.field.decks[0];
    let az = 6.2831853 * uv.y;
    let rd = vec3<f32>(vec2<f32>(sin(az), cos(az)) * sqrt(1.0 - uv.x * uv.x), uv.x);
    let shift = (vec2<f32>(scramble(id), scramble(id + 65536u)) - 0.5) * 65536.0;
    let interval = min(shell_intervals(rd.z, layer.y, layer.z).xy, vec2<f32>(92000.0));
    let length_m = interval.y - interval.x;
    let n = clamp(u32(ceil(length_m / 25.0)), 48u, 320u);
    let dt = length_m / f32(n);
    var tau = 0.0;
    for (var i = 0u; i < n; i++) {
        let p = rd * (interval.x + (f32(i) + 0.5) * dt);
        // Translating the sample must preserve its altitude over the sphere.
        let xy = p.xy + shift;
        let z = cloud_height(p) - dot(xy, xy) * (0.5 / u_atmo.observer_and_time.y);
        tau += volume_sample(vec3<f32>(xy, z), max(8.0, dt * 0.25), 1.0).x * dt;
        if (tau > 8.0) { break; }
    }
    return 1.0 - exp(-tau);
}

// A vertical ray within the core avoids confusing the sloping eyewall
// with the low cumulus. Exclude columns in the radial transition.
fn low_opacity(uv: vec2<f32>) -> f32 {
    let unit = 2.0 * uv - 1.0;
    if (dot(unit, unit) > 1.0) { return -1.0; }
    let xy = unit * CLEAR_EYE * u_atmo.field.cyclone.z;
    let low = u_atmo.field.eye_cloud;
    let dz = (low.z - low.y) / 48.0;
    var tau = 0.0;
    for (var i = 0u; i < 48u; i++) {
        let height = low.y + (f32(i) + 0.5) * dz;
        tau += volume_sample(vec3<f32>(xy, height), 8.0, 1.0).x * dz;
    }
    return 1.0 - exp(-tau);
}

@compute @workgroup_size(8, 8, 1)
fn probe(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x + 256u * id.y;
    let uv = (vec2<f32>(id.xy) + 0.5) / 256.0;
    if (u_atmo.field.eye_cloud.x > 0.0) {
        opacity[index] = low_opacity(uv);
    } else {
        opacity[index] = sky_opacity(uv, index);
    }
}
