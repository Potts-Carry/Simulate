// Cumulus grown in a fluid simulation. A table lists the clouds around every square
// kilometre, and a volume holds five ages of one cloud, from a fresh heap to a tower.

// First level in the volume, number of levels, metres in a level and radius in metres.
const CUMULUS_STAGES: array<vec4<f32>, 5> = array<vec4<f32>, 5>(
    vec4<f32>(0.0, 48.0, 20.0, 979.0),
    vec4<f32>(48.0, 64.0, 19.0, 1200.0),
    vec4<f32>(112.0, 104.0, 17.2, 1396.0),
    vec4<f32>(216.0, 152.0, 15.2, 1325.0),
    vec4<f32>(368.0, 192.0, 14.0, 1547.0),
);
const CUMULUS_WIDTH_M: f32 = 4160.0;
const CUMULUS_SQUARE_M: f32 = 1000.0;
const CUMULUS_SIDE: i32 = 192;
const CUMULUS_LIST: i32 = 12;
// Edge of a texel in the simulation.
const CUMULUS_TEXEL_M: f32 = 20.0;
const CUMULUS_SMALLEST: f32 = 3.0;
const CUMULUS_FOOT: f32 = 6.0;
// Farthest a stored distance reaches from the surface.
const CUMULUS_BAND_M: f32 = 160.0;

// The layer that the table describes, or none.
fn is_cumulus(deck: u32) -> bool {
    return f32(deck) == u_atmo.field.cumulus.x;
}

// Metres from the corner of the table, and the square that holds the point.
fn cumulus_at(p: vec3<f32>) -> vec2<f32> {
    let east = u_atmo.field.cumulus_east;
    let north = u_atmo.field.cumulus_north;
    return vec2<f32>(dot(p, east.xyz) + east.w, dot(p, north.xyz) + north.w);
}

fn outside_table(square: vec2<i32>) -> bool {
    return any(square < vec2<i32>(0)) || any(square >= vec2<i32>(CUMULUS_SIDE));
}

// False where no cloud reaches, which saves the look at the volume.
fn cumulus_near(p: vec3<f32>, up_m: f32) -> bool {
    let square = vec2<i32>(floor(cumulus_at(p) / CUMULUS_SQUARE_M));
    if (outside_table(square)) { return false; }
    let word = textureLoad(cumulus_table, square, 0, 0).y;
    var stages = CUMULUS_STAGES;
    let stage = stages[min((word >> 1u) & 7u, 4u)];
    return word != 0u && up_m < f32(word >> 14u) / 2048.0 * stage.z * (stage.y + 12.0);
}

// Shape in the units of a deck, share of undiluted cloud water, size of the cloud.
// `width` is the part of the sky that the sample stands for, in metres.
fn cumulus_shape(p: vec3<f32>, up_m: f32, width: f32) -> vec3<f32> {
    var best = vec3<f32>(-0.6, 0.0, 1.0);
    if (up_m <= 0.0) { return best; }
    let at = cumulus_at(p);
    let square = vec2<i32>(floor(at / CUMULUS_SQUARE_M));
    if (outside_table(square)) { return best; }
    let levels = f32(textureDimensions(cumulus_volume).z);
    var stages = CUMULUS_STAGES;
    for (var i = 0; i < CUMULUS_LIST; i++) {
        let word = textureLoad(cumulus_table, square, i, 0).xy;
        if (word.y == 0u) { break; }
        let stage = stages[min((word.y >> 1u) & 7u, 4u)];
        let scale = f32(word.y >> 14u) / 2048.0;
        let level = up_m / (scale * stage.z);
        // The tallest cloud comes first, so nothing after it reaches this height either.
        if (level > stage.y + 8.0) { break; }
        let centre = vec2<f32>(vec2<u32>(word.x & 0xffffu, word.x >> 16u)) * 3.0 - 2300.0;
        let away = (at - centre) / (scale * CUMULUS_WIDTH_M);
        let reach = (stage.w + 60.0) / CUMULUS_WIDTH_M;
        if (dot(away, away) > reach * reach) { continue; }
        let turn = 6.2831853 * f32((word.y >> 4u) & 1023u) / 1024.0;
        let axis = vec2<f32>(cos(turn), sin(turn));
        let uv = vec2<f32>(dot(away, axis), dot(away, vec2<f32>(-axis.y, axis.x))) + 0.5;
        let size = round(clamp(log2(2.0 * width / (CUMULUS_TEXEL_M * scale)), 0.0, CUMULUS_SMALLEST));
        let rim = 0.5 * exp2(size);
        // Read the foot a little above the base, where the cloud has its full width. Its
        // underside is then flat instead of round.
        let w = (stage.x + clamp(level, max(rim, CUMULUS_FOOT), stage.y - rim)) / levels;
        let texel = textureSampleLevel(cumulus_volume, repeat_sampler, vec3<f32>(uv, w), size).xy;
        // Every cloud ends at the condensation level.
        let inside = min((texel.x - 0.5) * 2.0 * CUMULUS_BAND_M * scale, up_m - 45.0);
        let shape = inside / 900.0 + 0.061;
        if (shape > best.x) { best = vec3<f32>(shape, texel.y, scale); }
    }
    return best;
}
