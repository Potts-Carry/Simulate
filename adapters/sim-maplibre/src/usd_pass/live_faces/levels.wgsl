// Draws a mip level from the next finer one: each texel is the mean of four. The views
// decode and encode sRGB, so the mean is one of light.

@group(0) @binding(0) var finer: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let corner = vec2<i32>(at.xy) * 2;
    let upper = textureLoad(finer, corner, 0) + textureLoad(finer, corner + vec2<i32>(1, 0), 0);
    let lower = textureLoad(finer, corner + vec2<i32>(0, 1), 0)
        + textureLoad(finer, corner + vec2<i32>(1, 1), 0);
    return (upper + lower) * 0.25;
}
