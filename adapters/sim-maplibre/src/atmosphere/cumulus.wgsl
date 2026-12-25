// Cumulus grown in a fluid simulation. A table lists the clouds around every square
// kilometre, and a volume holds five ages of one cloud, from a fresh heap to a tower.

// First level in the volume, number of levels, metres in a level and radius in metres of the
// age in a word of the table. An array would be copied for every sample, which costs a sixth
// of the frame.
fn cumulus_stage(word: u32) -> vec4<f32> {
    switch (word >> 1u) & 7u {
        case 0u: { return vec4<f32>(0.0, 48.0, 20.0, 979.0); }
        case 1u: { return vec4<f32>(48.0, 64.0, 19.0, 1200.0); }
        case 2u: { return vec4<f32>(112.0, 104.0, 17.2, 1396.0); }
        case 3u: { return vec4<f32>(216.0, 152.0, 15.2, 1325.0); }
        default: { return vec4<f32>(368.0, 192.0, 14.0, 1547.0); }
    }
}
const CUMULUS_WIDTH_M: f32 = 4160.0;
const CUMULUS_SQUARE_M: f32 = 1000.0;
const CUMULUS_SIDE: i32 = 192;
const CUMULUS_LIST: i32 = 16;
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
    let stage = cumulus_stage(word);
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
    for (var i = 0; i < CUMULUS_LIST; i++) {
        let word = textureLoad(cumulus_table, square, i, 0).xy;
        if (word.y == 0u) { break; }
        let stage = cumulus_stage(word.y);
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

// One storm: core radius, depth, width of a sample, and the bearing that sets it apart.
struct Storm {
    radius: f32,
    depth: f32,
    width: f32,
    axis: vec2<f32>,
};

// Farther inside than this nothing changes the picture any more.
const STORM_SOLID_M: f32 = 240.0;

// Adds a tower to `best`, the metres inside the storm so far. `place` holds its position
// along and across the outflow in core radii, its scale per metre of core radius and its
// scale per metre of depth. `stage` is a row of `cumulus_stage`.
fn storm_tower(best: f32, at: vec2<f32>, up_m: f32, storm: Storm, place: vec4<f32>,
               stage: vec4<f32>, bearing: vec2<f32>) -> f32 {
    if (best > STORM_SOLID_M) { return best; }
    let tall = place.w * storm.depth;
    let level = up_m / (tall * stage.z);
    if (level > stage.y + 4.0) { return best; }
    let wide = place.z * storm.radius;
    let away = (at - place.xy * storm.radius) / (wide * CUMULUS_WIDTH_M);
    let reach = (stage.w + 60.0) / CUMULUS_WIDTH_M;
    if (dot(away, away) > reach * reach) { return best; }
    let axis = vec2<f32>(bearing.x * storm.axis.x - bearing.y * storm.axis.y,
        bearing.x * storm.axis.y + bearing.y * storm.axis.x);
    let uv = vec2<f32>(dot(away, axis), dot(away, vec2<f32>(-axis.y, axis.x))) + 0.5;
    let scale = min(wide, tall);
    let size = round(clamp(log2(2.0 * storm.width / (CUMULUS_TEXEL_M * scale)), 0.0, CUMULUS_SMALLEST));
    let rim = 0.5 * exp2(size);
    let w = (stage.x + clamp(level, max(rim, CUMULUS_FOOT), stage.y - rim)) / 560.0;
    let texel = textureSampleLevel(cumulus_volume, repeat_sampler, vec3<f32>(uv, w), size).x;
    return max(best, (texel - 0.5) * 2.0 * CUMULUS_BAND_M * scale);
}

// Metres inside the towers of a storm: the main updraft, a second core and ever younger
// towers on the side that the outflow leaves behind. `at` is relative to the core, along
// and across the outflow, `up_m` is above the base and `solid` the metres inside the updraft
// behind them. The tallest comes first.
fn storm_towers(place: vec2<f32>, up_m: f32, solid: f32, storm: Storm) -> f32 {
    // The wind aloft leans every tower into the outflow.
    let at = place - vec2<f32>(0.10 * storm.radius * up_m / storm.depth, 0.0);
    var best = max(solid, -600.0);
    best = storm_tower(best, at, up_m, storm, vec4<f32>(0.08, -0.04, 0.0007257, 0.0003512),
        vec4<f32>(368.0, 192.0, 14.0, 1547.0), vec2<f32>(0.92106, 0.38942));
    best = storm_tower(best, at, up_m, storm, vec4<f32>(-0.28, 0.42, 0.0006733, 0.0003289),
        vec4<f32>(216.0, 152.0, 15.2, 1325.0), vec2<f32>(-0.66628, 0.74571));
    best = storm_tower(best, at, up_m, storm, vec4<f32>(0.34, -0.5, 0.0005941, 0.0002650),
        vec4<f32>(216.0, 152.0, 15.2, 1325.0), vec2<f32>(-0.30733, -0.95160));
    best = storm_tower(best, at, up_m, storm, vec4<f32>(-0.72, -0.24, 0.0005729, 0.0002938),
        vec4<f32>(112.0, 104.0, 17.2, 1396.0), vec2<f32>(0.55437, -0.83227));
    best = storm_tower(best, at, up_m, storm, vec4<f32>(0.36, 0.6, 0.0006024, 0.0003416),
        vec4<f32>(48.0, 64.0, 19.0, 1200.0), vec2<f32>(0.36236, 0.93204));
    best = storm_tower(best, at, up_m, storm, vec4<f32>(-1.1, 0.16, 0.0004940, 0.0002862),
        vec4<f32>(48.0, 64.0, 19.0, 1200.0), vec2<f32>(-0.89676, -0.44252));
    best = storm_tower(best, at, up_m, storm, vec4<f32>(-1.44, -0.2, 0.0003735, 0.0001662),
        vec4<f32>(48.0, 64.0, 19.0, 1200.0), vec2<f32>(1.00000, 0.00000));
    return min(best, up_m - 60.0);
}

// The browser build carries no simulated clouds.
fn has_storm_towers() -> bool {
    return textureDimensions(cumulus_volume).z >= 560u;
}
