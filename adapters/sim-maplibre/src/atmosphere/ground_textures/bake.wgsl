// Draw the tileable ground textures: a raw tile, its smaller copies, and the packed
// result, in which tone and hue are ratios to the surroundings.

const SIDE: f32 = 1024.0;
const TILE_M: f32 = 4.0;
// Over this margin a tile passes into the ground before its first edge, so that it repeats.
const MARGIN_M: f32 = 0.6;
// The copy with 8 by 8 pixels holds the mean of each half metre.
const LOCAL_MIP: f32 = 7.0;
const TONE_RANGE: f32 = 3.0;
const HUE_RANGE: f32 = 2.0;

struct Tile {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) @interpolate(flat) mip: u32,
};

// An instance is a layer and a mip level, 16 levels to a layer.
@vertex
fn vs_main(@builtin(vertex_index) idx: u32, @builtin(instance_index) which: u32) -> Tile {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    return Tile(vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0), vec2<f32>(uv.x, 1.0 - uv.y), which / 16u, which % 16u);
}

// Slope east and north, reflectance, and red over green.
fn soil(layer: u32, p: vec2<f32>) -> vec4<f32> {
    var at = EarthAt(vec3<f32>(p.x, 0.0, p.y), 0.0, vec3<f32>(0.0, 1.0, 0.0),
        TILE_M / SIDE, EARTH_LOAM, 0.0, 0.0, 0.0, 0.0, 1.0);
    if (layer == 1u) {
        at.earth = EARTH_SANDY;
        at.cover = 0.52;
    } else if (layer == 2u) {
        at.loose = 1.5;
        at.cover = 0.0;
    }
    let look = earth_look(at);
    let light = dot(look.albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(look.normal.x, look.normal.z, light, look.albedo.r / look.albedo.g);
}

@fragment
fn fs_raw(in: Tile) -> @location(0) vec4<f32> {
    let p = in.uv * TILE_M;
    let over = smoothstep(vec2<f32>(TILE_M - MARGIN_M), vec2<f32>(TILE_M), p);
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < 4u; i++) {
        let far = vec2<f32>(f32(i & 1u), f32(i >> 1u));
        let share = mix(1.0 - over, over, far);
        let weight = share.x * share.y;
        if (weight > 0.0) { sum += weight * soil(in.layer, p - far * TILE_M); }
    }
    return sum;
}

@group(0) @binding(0) var larger: texture_2d<f32>;
@group(0) @binding(1) var raw: texture_2d_array<f32>;
@group(0) @binding(2) var tile_sampler: sampler;

@fragment
fn fs_half(in: Tile) -> @location(0) vec4<f32> {
    return textureSampleLevel(larger, tile_sampler, in.uv, 0.0);
}

// Dividing by the local mean leaves the photograph in charge of every patch wider than
// half a metre. Such patches would also show the repetition.
@fragment
fn fs_pack(in: Tile) -> @location(0) vec4<f32> {
    let here = textureSampleLevel(raw, tile_sampler, in.uv, in.layer, f32(in.mip));
    let mean = textureSampleLevel(raw, tile_sampler, in.uv, in.layer, max(LOCAL_MIP, f32(in.mip)));
    let ratio = here.ba / max(mean.ba, vec2<f32>(1e-4));
    return vec4<f32>(here.rg * 0.5 + 0.5, ratio / vec2<f32>(TONE_RANGE, HUE_RANGE));
}
