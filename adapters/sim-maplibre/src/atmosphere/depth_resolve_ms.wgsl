// Resolves a multisampled reversed-Z depth texture: x is the depth of the nearest surface,
// y the share of the pixel that surface covers.

@group(0) @binding(0) var ms_depth: texture_depth_multisampled_2d;

struct FullscreenOut {
    @builtin(position) clip: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> FullscreenOut {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    var out: FullscreenOut;
    out.clip = vec4<f32>(uv * 2.0 - vec2<f32>(1.0), 0.0, 1.0);
    return out;
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec2<f32> {
    let coord = vec2<i32>(pos.xy);
    let samples = textureNumSamples(ms_depth);
    var max_d = 0.0;
    for (var s = 0u; s < samples; s++) {
        max_d = max(max_d, textureLoad(ms_depth, coord, i32(s)));
    }
    var hits = 0u;
    for (var s = 0u; s < samples; s++) {
        hits += select(0u, 1u, textureLoad(ms_depth, coord, i32(s)) >= 0.7 * max_d);
    }
    return vec2<f32>(max_d, f32(hits) / f32(samples));
}
