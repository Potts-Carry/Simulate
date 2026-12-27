// Buildings from map outlines. Like the trees they leave raw colour with an alpha of zero,
// and the ground pass lights them with everything else.
@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
// Axes of the globe at the eye, then the offset of the tile.
@group(1) @binding(0) var<uniform> place: mat4x4<f32>;

struct House {
    @builtin(position) clip: vec4<f32>,
    @location(0) face: vec2<f32>, // metres along the wall and above the ground
    @location(1) @interpolate(flat) paint: vec4<f32>,
};

// Buildings sink into the ground between 3800 and 4600 m from the eye.
fn sink(p: vec3<f32>, above: f32) -> vec3<f32> {
    let gone = smoothstep(3800.0, 4600.0, length(p));
    return p - vec3<f32>(0.0, 0.0, gone * (max(above, 0.0) + 2.0));
}

@vertex
fn vs_house(@location(0) local: vec3<f32>, @location(1) face: vec2<f32>,
            @location(2) paint: vec4<f32>) -> House {
    let p = sink((place * vec4<f32>(local, 1.0)).xyz, face.y);
    return House(u_atmo.curr_clip_from_enu * vec4<f32>(p, 1.0), face, paint);
}

@vertex
fn vs_house_shadow(@location(0) local: vec3<f32>) -> @builtin(position) vec4<f32> {
    let p = (place * vec4<f32>(local, 1.0)).xyz;
    return sun_clip(p, u_atmo.sun_dir_and_vis.xyz);
}

// Share of a pixel of width `w` around `x` inside of the part `lo..hi` of each repeated unit.
// Far off it settles at the mean, so that a front does not shimmer.
fn repeated(x: f32, w: f32, lo: f32, hi: f32) -> f32 {
    let width = max(w, 0.001);
    let a = x - 0.5 * width;
    let b = x + 0.5 * width;
    let whole = (floor(b) - floor(a)) * (hi - lo);
    return clamp((whole + clamp(fract(b), lo, hi) - clamp(fract(a), lo, hi)) / width, 0.0, 1.0);
}

@fragment
fn fs_house(in: House) -> @location(0) vec4<f32> {
    let width = fwidth(in.face);
    var color = in.paint.rgb;
    if (in.paint.a > 0.13 && in.paint.a < 0.38) {
        // Sheets of metal, with a seam every few metres.
        color *= 1.0 - 0.16 * repeated(in.face.x / 5.0, width.x / 5.0, 0.0, 0.05);
    } else if (in.paint.a < 0.75) {
        let office = in.paint.a > 0.38;
        let bay = select(3.1, 1.7, office);
        let storey = select(2.9, 3.5, office);
        let part = select(vec4<f32>(0.34, 0.68, 0.32, 0.78), vec4<f32>(0.08, 0.92, 0.22, 0.86), office);
        let across = repeated(in.face.x / bay, width.x / bay, part.x, part.y);
        let up = repeated(in.face.y / storey, width.y / storey, part.z, part.w);
        let glass = across * up * smoothstep(0.4, 0.9, in.face.y);
        color = mix(color, vec3<f32>(0.20, 0.235, 0.27), 0.86 * glass);
        // Damp and dirt collect at the foot of a wall.
        color *= mix(0.84, 1.0, smoothstep(-0.5, 1.8, in.face.y));
    }
    let linear = pow((color + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return vec4<f32>(select(color, linear, TARGET_ENCODES), 0.0);
}
