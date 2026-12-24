// Density of a thunderstorm in 32 horizontal slices of 2048 points each.
@group(0) @binding(12) var<storage, read_write> density: array<f32>;

// Same sequence as `spot` in the test.
fn spot(i: u32) -> vec2<f32> {
    return fract(0.5 + f32(i) * vec2<f32>(0.75487767, 0.56984029)) * 2.0 - 1.0;
}

@compute @workgroup_size(8, 8)
fn probe(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = u_atmo.field.cells[0];
    let h = (f32(id.y / 8u) + 0.5) / 32.0;
    let xy = cell.position.xy + 3.0 * cell.radii.x * spot(256u * (id.y % 8u) + id.x);
    let height = mix(cell.position.z, cell.position.w, h);
    let p = vec3<f32>(xy, height - u_atmo.observer_and_time.x);
    density[256u * id.y + id.x] = volume_sample(p, 60.0, 0.0).x;
}
