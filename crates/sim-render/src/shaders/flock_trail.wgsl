// Translucent wake / trajectory ribbon for predators and turn-wave indicators.
// Compatible with WebGPU and WebGL2 (GLSL ES 3.00): vertex buffer + uniform buffer only.

struct FlockUniforms {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_forward: vec4<f32>,
    sun_dir: vec4<f32>,
    fog_color: vec4<f32>,
    style_params: vec4<f32>,
    ambient_color: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: FlockUniforms;

struct VsIn {
    @location(0) pos_rel: vec3<f32>,
    @location(1) color_rgba: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color_rgba: vec4<f32>,
    @location(1) dist: f32,
};

fn aces_approx(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@vertex
fn vs_trail(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = u.view_proj * vec4<f32>(in.pos_rel, 1.0);
    out.color_rgba = in.color_rgba;
    out.dist = length(in.pos_rel);
    return out;
}

@fragment
fn fs_trail(in: VsOut) -> @location(0) vec4<f32> {
    let fog_density = u.sun_dir.w;
    let fog_t = clamp(1.0 - exp(-in.dist * fog_density * 0.7), 0.0, 0.72);
    let col = mix(in.color_rgba.rgb, u.fog_color.rgb, fog_t);
    let mapped = aces_approx(col * u.style_params.w);
    return vec4<f32>(mapped, in.color_rgba.a * (1.0 - fog_t * 0.55));
}
