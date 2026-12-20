// Fullscreen procedural backdrop for minimalist biological flocking scenes.
// Compatible with WebGPU and WebGL2 (GLSL ES 3.00): uniform buffer only.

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

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_backdrop(@builtin(vertex_index) idx: u32) -> VsOut {
    // Oversized fullscreen triangle covering [-1, 1]^2.
    var pos = vec2<f32>(-1.0, -1.0);
    if (idx == 1u) {
        pos = vec2<f32>(3.0, -1.0);
    } else if (idx == 2u) {
        pos = vec2<f32>(-1.0, 3.0);
    }
    var out: VsOut;
    out.clip_pos = vec4<f32>(pos, 0.0, 1.0);
    out.ndc = pos;
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn aces_approx(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p = fract(p_in * vec2<f32>(123.34, 456.21));
    p = p + dot(p, p + 45.32);
    return fract(p.x * p.y);
}

fn avian_dusk_sky(ray: vec3<f32>, sun: vec3<f32>, time_s: f32) -> vec3<f32> {
    let elev = clamp(ray.y, -0.35, 1.0);
    let h = clamp(elev, 0.0, 1.0);

    // Rich Roman twilight palette: warm amber-rose horizon -> violet dusk -> indigo zenith.
    let zenith = srgb_to_linear(vec3<f32>(0.10, 0.12, 0.25));
    let mid_sky = srgb_to_linear(vec3<f32>(0.36, 0.29, 0.46));
    let peach = srgb_to_linear(vec3<f32>(0.86, 0.50, 0.46));
    let horizon = srgb_to_linear(vec3<f32>(0.97, 0.69, 0.47));
    let ground_haze = srgb_to_linear(vec3<f32>(0.24, 0.18, 0.24));

    var sky = mix(horizon, peach, smoothstep(0.0, 0.10, h));
    sky = mix(sky, mid_sky, smoothstep(0.08, 0.30, h));
    sky = mix(sky, zenith, smoothstep(0.24, 0.68, h));

    // Subtle warm Mie glow around the setting sun and along the dusk horizon band.
    let mu = max(dot(ray, sun), 0.0);
    let sun_halo = pow(mu, 7.0) * 0.55 + pow(mu, 48.0) * 0.85;
    let sun_disc = smoothstep(0.9965, 0.9992, mu) * 1.4;
    let horizon_band = exp(-abs(elev) * 9.5) * (0.28 + 0.45 * pow(mu, 2.0));
    let warm_glow = srgb_to_linear(vec3<f32>(1.0, 0.78, 0.52));
    sky = sky + warm_glow * (sun_halo + sun_disc + horizon_band);

    // Delicate backlit cirrus cloud wisps.
    if (ray.y > 0.02) {
        let uv_c = ray.xz / (ray.y + 0.18) + vec2<f32>(time_s * 0.004, 0.0);
        let w1 = sin(uv_c.x * 1.7 + sin(uv_c.y * 2.3) * 0.8) * 0.5 + 0.5;
        let w2 = sin(uv_c.y * 3.8 - uv_c.x * 0.9 + 1.2) * 0.5 + 0.5;
        let wisp = pow(w1 * w2, 2.4) * smoothstep(0.02, 0.18, ray.y) * smoothstep(0.72, 0.22, ray.y);
        let wisp_col = mix(srgb_to_linear(vec3<f32>(0.92, 0.61, 0.49)), warm_glow, pow(mu, 3.0));
        sky = sky + wisp_col * wisp * 0.26;
    }

    // Soft distant dusk horizon haze & very low ridge silhouette so elevated flocks float in sky.
    let az = atan2(ray.z, ray.x);
    let ridge = -0.42
        + 0.022 * sin(az * 3.0 + 0.4)
        + 0.011 * sin(az * 7.0 - 1.1)
        + 0.005 * sin(az * 13.0 + 2.3);
    if (ray.y < ridge + 0.03) {
        let blend = smoothstep(ridge + 0.03, ridge - 0.01, ray.y);
        let ridge_col = mix(
            srgb_to_linear(vec3<f32>(0.24, 0.17, 0.28)),
            srgb_to_linear(vec3<f32>(0.11, 0.09, 0.17)),
            smoothstep(ridge, -0.68, ray.y),
        );
        sky = mix(sky, ridge_col, blend);
    }

    return sky;
}

fn pelagic_ocean(ray: vec3<f32>, sun: vec3<f32>, time_s: f32, ndc: vec2<f32>) -> vec3<f32> {
    let up_t = clamp(ray.y * 0.5 + 0.5, 0.0, 1.0);
    let abyss = srgb_to_linear(vec3<f32>(0.02, 0.11, 0.24));
    let deep = srgb_to_linear(vec3<f32>(0.04, 0.26, 0.42));
    let mid = srgb_to_linear(vec3<f32>(0.08, 0.46, 0.61));
    let surface = srgb_to_linear(vec3<f32>(0.24, 0.71, 0.82));
    let snell = srgb_to_linear(vec3<f32>(0.70, 0.95, 0.98));

    var col = mix(abyss, deep, smoothstep(0.0, 0.34, up_t));
    col = mix(col, mid, smoothstep(0.28, 0.62, up_t));
    col = mix(col, surface, smoothstep(0.56, 0.92, up_t));

    // Overhead sunlit Snell's window glow.
    let mu = max(dot(ray, sun), 0.0);
    let window_glow = pow(mu, 4.0) * 0.55 + pow(mu, 22.0) * 0.75;
    col = col + snell * window_glow * smoothstep(-0.2, 0.55, ray.y);

    // Diagonal volumetric crepuscular sunbeams slicing downward through water.
    let proj_axis = ray.xy - sun.xy * dot(ray.xy, sun.xy);
    let beam_coord = proj_axis.x * 11.0 + proj_axis.y * 3.0 + time_s * 0.08;
    let b1 = pow(sin(beam_coord) * 0.5 + 0.5, 5.0);
    let b2 = pow(sin(beam_coord * 1.9 + 1.7 - time_s * 0.05) * 0.5 + 0.5, 7.0);
    let beam_env = smoothstep(-0.35, 0.55, ray.y) * smoothstep(-0.3, 0.6, mu);
    col = col + snell * (b1 * 0.14 + b2 * 0.11) * beam_env;

    // Subtle upper water caustic shimmer.
    if (ray.y > 0.12) {
        let uv_w = ray.xz / (ray.y + 0.15);
        let c1 = sin(uv_w.x * 5.0 + time_s * 0.4) * sin(uv_w.y * 4.5 - time_s * 0.35);
        let caust = pow(max(c1, 0.0), 3.0) * smoothstep(0.12, 0.55, ray.y);
        col = col + snell * caust * 0.10;
    }

    // Delicate screen-isotropic plankton dust (zero stretching at steep overhead angles).
    let cell_uv = ndc * vec2<f32>(16.0, 9.0) + vec2<f32>(0.0, time_s * 0.03);
    let cell = floor(cell_uv);
    let local = fract(cell_uv) - 0.5;
    let rnd = hash21(cell);
    let offset = vec2<f32>(hash21(cell + 7.1), hash21(cell + 13.7)) - 0.5;
    let d = length(local - offset * 0.55);
    let speck = smoothstep(0.065, 0.0, d) * step(0.92, rnd);
    col = col + snell * speck * 0.065;

    return col;
}

fn clean_lab(ray: vec3<f32>, ndc: vec2<f32>) -> vec3<f32> {
    let low = srgb_to_linear(vec3<f32>(0.05, 0.075, 0.125));
    let mid = srgb_to_linear(vec3<f32>(0.095, 0.135, 0.21));
    let high = srgb_to_linear(vec3<f32>(0.045, 0.065, 0.11));
    let h = abs(ray.y);
    var col = mix(mid, high, smoothstep(0.0, 0.85, max(ray.y, 0.0)));
    col = mix(col, low, smoothstep(0.0, 0.65, max(-ray.y, 0.0)));
    let vig = 1.0 - dot(ndc * 0.42, ndc * 0.42);
    col = col * (0.86 + 0.14 * clamp(vig, 0.0, 1.0));
    col = col + srgb_to_linear(vec3<f32>(0.04, 0.08, 0.14)) * exp(-h * 8.0) * 0.35;
    return col;
}

@fragment
fn fs_backdrop(in: VsOut) -> @location(0) vec4<f32> {
    let tan_half_fov = u.cam_right.w;
    let aspect = u.cam_up.w;
    let time_s = u.cam_forward.w;
    let mode = u.fog_color.w;
    let sun = normalize(u.sun_dir.xyz);

    let ray = normalize(
        u.cam_forward.xyz
        + u.cam_right.xyz * (in.ndc.x * aspect * tan_half_fov)
        + u.cam_up.xyz * (in.ndc.y * tan_half_fov)
    );

    var col: vec3<f32>;
    if (mode < 0.5) {
        col = avian_dusk_sky(ray, sun, time_s);
    } else if (mode < 1.5) {
        col = pelagic_ocean(ray, sun, time_s, in.ndc);
    } else {
        col = clean_lab(ray, in.ndc);
    }

    let exposed = aces_approx(col * u.style_params.w);
    return vec4<f32>(exposed, 1.0);
}
