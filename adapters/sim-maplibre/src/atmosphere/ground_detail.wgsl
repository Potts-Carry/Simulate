// Grass, thin turf and soil near the aircraft, over the enlarged photograph, and a fine
// grain on pavement. The textures hold ratios, so the photograph keeps the colours.

@group(0) @binding(17) var ground_tiles: texture_2d_array<f32>;
@group(0) @binding(18) var ground_sampler: sampler;

const GROUND_TILE_M: f32 = 4.0;
// The second, larger copy is turned, and 64 tiles are still a whole number of its own.
const GROUND_TURN: mat2x2<f32> = mat2x2<f32>(0.125, 0.046875, -0.046875, 0.125);

struct Footprint {
    x: vec2<f32>, // metres east and north to the next pixel
    y: vec2<f32>,
    cover: f32,   // share of the pixel that is ground, not a tree or a building
};

// How far the photograph shows vegetation or bare soil here, and how far grey pavement or
// gravel. Water is blue, and keeps the photograph alone.
fn ground_kind(base: vec3<f32>, grass: f32) -> vec2<f32> {
    let warm = (base.r - base.b) / (0.02 + base.r);
    let alive = max(grass, smoothstep(0.10, 0.30, warm));
    let grey = smoothstep(-0.30, -0.12, warm) * smoothstep(0.03, 0.10, base.g);
    return vec2<f32>(alive, grey * (1.0 - alive));
}

fn ground_tile(layer: i32, uv: vec2<f32>, x: vec2<f32>, y: vec2<f32>) -> vec4<f32> {
    let packed = textureSampleGrad(ground_tiles, ground_sampler, uv, layer, x, y);
    return vec4<f32>(packed.rg * 2.0 - 1.0, packed.b * 3.0, packed.a * 2.0);
}

// Soil passes into thin turf, and thin turf into a closed sward.
fn ground_close(uv: vec2<f32>, x: vec2<f32>, y: vec2<f32>, green: f32) -> vec4<f32> {
    let step = clamp(green, 0.0, 1.0) * 2.0;
    if (step >= 1.99) { return ground_tile(0, uv, x, y); }
    let bare = select(1, 2, step < 1.0);
    return mix(ground_tile(bare, uv, x, y), ground_tile(bare - 1, uv, x, y), fract(step));
}

fn ground_detail(ground: Ground, base: vec3<f32>, p: vec3<f32>, grass: f32, free: f32,
                 foot: Footprint) -> Ground {
    let kind = ground_kind(base, grass);
    let weight = (kind.x + kind.y) * free * foot.cover;
    let scale = u_atmo.ground_grid.z;
    let x = foot.x * scale;
    let y = foot.y * scale;
    // In tiles, across the narrow side of the pixel. Even the larger copy is a plain
    // mean once a pixel spans two metres.
    let narrow = min(length(x), length(y));
    if (weight < 0.01 || narrow > 0.5) { return ground; }
    let uv = u_atmo.ground_grid.xy + p.xy * scale;
    // The sward is the one layer that looks right enlarged: the others have pebbles.
    let wide = ground_tile(0, GROUND_TURN * uv, GROUND_TURN * x, GROUND_TURN * y);
    var tone = max(1.0 + 1.5 * (wide.z - 1.0), 0.25);
    var hue = 1.0;
    var slope = wide.xy * 0.5;
    if (narrow < 0.07) {
        let close = ground_close(uv, x, y, max(grass, kind.y));
        tone *= close.z;
        hue = close.w;
        slope += close.xy * 0.6;
    }
    // Tussocks and thin places, a few decimetres to some metres wide.
    let clump = material_noise(cloud_world(p) / 16.0, kind.x * (1.0 - smoothstep(0.03, 0.2, narrow)));
    tone *= max(1.0 + dot(clump, vec3<f32>(0.55, 0.45, 0.35)), 0.5);
    // Pavement is smoother than soil, and has no colour of its own.
    let rough = kind.x + 0.45 * kind.y;
    tone = mix(1.0, tone, rough);
    hue = mix(1.0, hue, kind.x);
    slope *= rough;
    let tint = vec3<f32>(sqrt(hue), 1.0 / sqrt(hue), 1.0);
    let albedo = min(ground.albedo * tint * tone, vec3<f32>(0.95));
    return Ground(mix(ground.albedo, albedo, weight),
        orient_surface(ground.normal, vec3<f32>(slope * weight, 0.0)), ground.damp);
}
