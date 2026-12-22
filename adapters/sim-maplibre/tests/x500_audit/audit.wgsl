struct Frame {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    key_dir: vec4<f32>,
    key_col: vec4<f32>,
    rim_dir: vec4<f32>,
    rim_col: vec4<f32>,
    fill_col: vec4<f32>,
    sky_top: vec4<f32>,
    sky_hor: vec4<f32>,
};
struct Draw {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    emissive: vec4<f32>,
    params: vec4<f32>,
    detail: vec4<f32>,
    soot: vec4<f32>,
};
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> draw: Draw;
@group(1) @binding(0) var skin_albedo: texture_2d<f32>;
@group(1) @binding(1) var skin_normal: texture_2d<f32>;
@group(1) @binding(2) var skin_orm: texture_2d<f32>;
@group(1) @binding(3) var skin_sampler: sampler;
struct VIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) occlusion: f32,
    @location(4) tangent: vec4<f32>,
};
struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) occlusion: f32,
    @location(4) tangent: vec4<f32>,
};
struct BgOut { @builtin(position) clip: vec4<f32>, @location(0) ndc: vec2<f32> };
@vertex fn vs_bg(@builtin(vertex_index) i: u32) -> BgOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    let ndc = uv * 2.0 - vec2<f32>(1.0);
    return BgOut(vec4<f32>(ndc, 0.0, 1.0), ndc);
}
@fragment fn fs_bg(in: BgOut) -> @location(0) vec4<f32> {
    let t = clamp(in.ndc.y * 0.5 + 0.5, 0.0, 1.0);
    let col = mix(frame.sky_hor.rgb, frame.sky_top.rgb, smoothstep(0.0, 1.0, t));
    return vec4<f32>(display(col * 0.42, 1.5), 1.0);
}
@vertex fn vs(in: VIn) -> VOut {
    let wp = draw.model * vec4<f32>(in.position, 1.0);
    let n = (draw.model * vec4<f32>(in.normal, 0.0)).xyz;
    let tg = vec4<f32>((draw.model * vec4<f32>(in.tangent.xyz, 0.0)).xyz, in.tangent.w);
    return VOut(frame.view_proj * wp, wp.xyz, n, in.uv, in.occlusion, tg);
}
fn env_col(r: vec3<f32>) -> vec3<f32> {
    let up = clamp(r.z * 0.5 + 0.5, 0.0, 1.0);
    let base = mix(frame.fill_col.rgb * 0.55, frame.sky_top.rgb * 1.15, up);
    let band = smoothstep(0.18, 0.0, abs(r.z)) * frame.sky_hor.rgb * 0.75;
    let lobe = pow(max(dot(r, normalize(frame.key_dir.xyz)), 0.0), 12.0) * frame.key_col.rgb * 0.65;
    return base + band + lobe;
}
fn brdf(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, rad: vec3<f32>, a: vec3<f32>, m: f32, r: f32) -> vec3<f32> {
    let nl = max(dot(n, l), 0.0);
    if (nl <= 0.0) { return vec3<f32>(0.0); }
    let h = normalize(l + v);
    let nv = max(dot(n, v), 0.001);
    let f0 = mix(vec3<f32>(0.04), a, m);
    let f = fresnel(f0, dot(h, v));
    let sp = f * ggx(max(dot(n, h), 0.0), r) * 0.25 / max(nv * max(nl, 0.001), 0.05);
    let df = (vec3<f32>(1.0) - f) * (1.0 - m) * a / PI;
    return (df + sp * min(nl * 4.0, 1.0)) * rad * nl;
}
@fragment fn fs_opaque(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var gn = normalize(in.normal);
    if (!front) { gn = -gn; }
    var alb = draw.base_color.rgb;
    var met = draw.emissive.w;
    var rgh = clamp(draw.params.x, 0.04, 1.0);
    var ao = clamp(in.occlusion, 0.0, 1.0);
    var n = gn;
    if (draw.params.w > 4.5) {
        let orm = textureSample(skin_orm, skin_sampler, in.uv);
        let bump = textureSample(skin_normal, skin_sampler, in.uv).rg * 2.0 - vec2<f32>(1.0);
        let t = normalize(in.tangent.xyz - gn * dot(gn, in.tangent.xyz) + vec3<f32>(1e-6, 0.0, 0.0));
        let b = cross(gn, t) * select(-1.0, 1.0, in.tangent.w >= 0.0);
        alb = textureSample(skin_albedo, skin_sampler, in.uv).rgb;
        ao *= orm.r; rgh = clamp(orm.g, 0.04, 1.0); met = orm.b;
        n = normalize(t * bump.x + b * bump.y + gn * sqrt(max(1.0 - dot(bump, bump), 0.0)));
    }
    let v = normalize(frame.eye.xyz - in.world);
    let nv = max(dot(n, v), 0.001);
    let f0 = mix(vec3<f32>(0.04), alb, met);
    let env_f = f0 + (max(vec3<f32>(1.0 - rgh), f0) - f0) * pow(1.0 - nv, 5.0);
    let dir_l = brdf(n, v, normalize(frame.key_dir.xyz), frame.key_col.rgb, alb, met, rgh)
        + brdf(n, v, normalize(frame.rim_dir.xyz), frame.rim_col.rgb, alb, met, rgh);
    let hemi = mix(frame.fill_col.rgb * 0.45, frame.sky_top.rgb * 0.9, clamp(n.z * 0.5 + 0.5, 0.0, 1.0));
    let amb = hemi * (vec3<f32>(1.0) - env_f) * (1.0 - met) * alb / PI * multi_bounce(ao, alb * (1.0 - met))
        + env_col(reflect(-v, n)) * env_f * specular_occlusion(nv, ao, rgh) * 1.15;
    return vec4<f32>(display(dir_l + amb + draw.emissive.rgb, 1.5), 1.0);
}
@fragment fn fs_glass(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var n = normalize(in.normal);
    if (!front) { n = -n; }
    let v = normalize(frame.eye.xyz - in.world);
    let f = 0.06 + 0.94 * pow(1.0 - clamp(abs(dot(n, v)), 0.0, 1.0), 5.0);
    let col = env_col(reflect(-v, n)) * f * 1.4
        + brdf(n, v, normalize(frame.key_dir.xyz), frame.key_col.rgb, vec3<f32>(0.08, 0.22, 0.28), 0.1, 0.06);
    return vec4<f32>(display(col, 1.5), clamp(draw.base_color.a * 0.55 + f * 0.7, 0.18, 0.92));
}
