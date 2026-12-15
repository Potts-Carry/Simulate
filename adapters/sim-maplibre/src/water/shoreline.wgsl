// Each instance covers the capsule within which this segment can affect a
// wave. Interpolate coordinates in the tangent frame of the segment.
struct Segment {
    @builtin(position) clip: vec4<f32>,
    @location(0) along_across: vec2<f32>,
    @location(1) @interpolate(flat) length_m: f32,
    @location(2) @interpolate(flat) channel: f32,
};

@vertex
fn vs_shore(@builtin(vertex_index) i: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>) -> Segment {
    let start = (draw.enu_from_tile * vec4<f32>(a.xyz, 1.0)).xy;
    let end = (draw.enu_from_tile * vec4<f32>(b.xyz, 1.0)).xy;
    let span = max(length(end - start), 0.0001);
    let tangent = (end - start) / span;
    let across = vec2<f32>(-tangent.y, tangent.x);
    let u = select(-SHORE_REACH_M, span + SHORE_REACH_M, i >= 2u);
    let v = select(-SHORE_REACH_M, SHORE_REACH_M, (i & 1u) == 1u);
    let p = start + u * tangent + v * across;
    let xy = p * vec2<f32>(2.0, -2.0) / SHORE_WIDTH_M;
    return Segment(vec4<f32>(xy, 0.0, 1.0), vec2<f32>(u, v), span, a.w);
}

@fragment
fn fs_shore(in: Segment) -> @location(0) vec4<f32> {
    let nearest = vec2<f32>(clamp(in.along_across.x, 0.0, in.length_m), 0.0);
    let d = min(1.0, distance(in.along_across, nearest) / SHORE_REACH_M);
    let lane = vec4<f32>(0.0, 1.0, 2.0, 3.0);
    return select(vec4<f32>(1.0), vec4<f32>(d), lane == vec4<f32>(in.channel));
}
