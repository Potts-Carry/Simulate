// The physical view normally stores sRGB bytes in an unorm texture. Decode
// the background once, after every emitter has added linear irradiance.
// The attachment performs the transfer for sRGB views. HDR stays linear.
@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var irradiance: texture_2d<f32>;

@vertex
fn vs_resolve(@builtin(vertex_index) id: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((id << 1u) & 2u), f32(id & 2u));
    return vec4<f32>(2.0 * p - 1.0, 0.0, 1.0);
}

@fragment
fn fs_resolve(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(pos.xy - wu.light_rect.xy);
    let energy = textureLoad(irradiance, pixel, 0).rgb;
    if (all(energy <= vec3<f32>(0.0))) { discard; }
    let base = textureLoad(scene, pixel, 0);
    if (LIGHT_HDR) {
        return vec4<f32>(base.rgb + energy, base.a);
    }
    let background = select(srgb_to_linear(base.rgb), base.rgb, TARGET_ENCODES);
    // Smooth saturation into the remaining headroom of each linear channel.
    // No light can darken the background or cover a neighbouring emitter.
    let response = 1.0 - exp(-energy);
    let linear = background + (1.0 - background) * response;
    return vec4<f32>(encode_target(linear), base.a);
}
