// A 1.5 km local window with 2 m pixels. The field stores distance divided by the reach.
const SHORE_WIDTH_M: f32 = 1536.0;
const SHORE_REACH_M: f32 = 80.0;

fn shore_uv(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(0.5) + p / SHORE_WIDTH_M;
}

fn shore_coverage(p: vec3<f32>) -> f32 {
    return (1.0 - smoothstep(0.34, 0.49, max(abs(p.x), abs(p.y)) / SHORE_WIDTH_M))
        * (1.0 - smoothstep(780.0, 1550.0, abs(p.z)));
}
