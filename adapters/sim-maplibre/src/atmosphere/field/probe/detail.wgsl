// Sample the edge detail of a cloud at 32 heights above its base.
@group(0) @binding(12) var<storage, read_write> detail: array<f32>;

@compute @workgroup_size(8, 8, 1)
fn probe(@builtin(global_invocation_id) id: vec3<u32>) {
    let index = id.x + 256u * id.y;
    let h = 0.30 * (f32(id.y >> 3u) + 0.5) / 32.0;
    // Strides that share no factor with the texture periods.
    let place = vec3<f32>(f32(id.x) * 173.0, f32(id.y & 7u) * 1237.0, f32(id.x) * 59.0 + 411.0);
    detail[index] = erode(place, h, 25.0);
}
