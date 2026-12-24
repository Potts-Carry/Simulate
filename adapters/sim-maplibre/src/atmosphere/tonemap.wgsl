// Unified HDR bloom composite, smooth EV exposure, and AgX-inspired / ACES filmic tonemapping.

@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var hdr_scene: texture_2d<f32>;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var clamp_sampler: sampler;
@group(0) @binding(4) var eye_tex: texture_2d<f32>;

struct FullscreenOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> FullscreenOut {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    var out: FullscreenOut;
    out.clip = vec4<f32>(uv * 2.0 - vec2<f32>(1.0), 0.0, 1.0);
    out.uv = vec2<f32>(uv.x, 1.0 - uv.y);
    return out;
}

// AgX-style sigmoid contrast + graceful golden-hour highlight desaturation.
const AGX_INSET: mat3x3<f32> = mat3x3<f32>(
    vec3<f32>(0.84247906, 0.04232824, 0.04237565),
    vec3<f32>(0.07843360, 0.87846864, 0.07843360),
    vec3<f32>(0.07922375, 0.07916613, 0.87914297),
);
const AGX_OUTSET: mat3x3<f32> = mat3x3<f32>(
    vec3<f32>(1.19687900, -0.05289685, -0.05297163),
    vec3<f32>(-0.09802088, 1.15190312, -0.09804345),
    vec3<f32>(-0.09902974, -0.09896117, 1.15107367),
);

fn agx_contrast(x: vec3<f32>) -> vec3<f32> {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}

fn agx_tonemap(hdr: vec3<f32>) -> vec3<f32> {
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var val = AGX_INSET * max(hdr, vec3<f32>(1e-6));
    val = clamp(log2(max(val, vec3<f32>(1e-6))), vec3<f32>(min_ev), vec3<f32>(max_ev));
    val = (val - min_ev) / (max_ev - min_ev);
    val = agx_contrast(val);
    val = AGX_OUTSET * val;
    val = pow(max(val, vec3<f32>(0.0)), vec3<f32>(2.2));
    return clamp(val, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Sunlit cloud reaches a clean white instead of a grey.
const BASE_EXPOSURE: f32 = 1.35;

// Linear up to a knee, then an exponential approach to white with a continuous slope.
// A larger `snap` gets to white sooner. Too much of it flattens the lit side of a cloud.
fn film_shoulder(x: vec3<f32>, snap: f32) -> vec3<f32> {
    let knee = 0.30;
    let over = max(x - vec3<f32>(knee), vec3<f32>(0.0)) / (1.0 - knee);
    return min(x, vec3<f32>(knee)) + (1.0 - knee) * (vec3<f32>(1.0) - exp(-over * (1.0 + snap * over)));
}

fn encode_srgb(linear_rgb: vec3<f32>) -> vec3<f32> {
    let c = clamp(linear_rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if (TARGET_ENCODES) {
        return c;
    }
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

// Estimate the local silhouette tangent in perceptual luminance. Sample
// along it to preserve the edge. Reject taps outside the immediate
// range so a thin light or a bright glint cannot bleed into the next pixel.
fn edge_light(c: vec3<f32>) -> f32 {
    let l = max(dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
    return sqrt(l / (1.0 + l));
}

fn resolve_silhouette(uv: vec2<f32>, center: vec3<f32>) -> vec3<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(hdr_scene));
    let a = texel * 0.55;
    let b = vec2<f32>(a.x, -a.y);
    let nw = edge_light(textureSampleLevel(hdr_scene, clamp_sampler, uv - a, 0.0).rgb);
    let ne = edge_light(textureSampleLevel(hdr_scene, clamp_sampler, uv + b, 0.0).rgb);
    let sw = edge_light(textureSampleLevel(hdr_scene, clamp_sampler, uv - b, 0.0).rgb);
    let se = edge_light(textureSampleLevel(hdr_scene, clamp_sampler, uv + a, 0.0).rgb);
    let lo = min(min(nw, ne), min(sw, se));
    let hi = max(max(nw, ne), max(sw, se));
    let range = hi - lo;
    let contrast = max(0.022, hi * 0.13);
    if (range < contrast) { return center; }
    let gradient = vec2<f32>(ne + se - nw - sw, sw + se - nw - ne);
    let tangent = vec2<f32>(gradient.y, -gradient.x) / max(length(gradient), 0.001);
    let offset = tangent * texel * 1.12;
    let left = textureSampleLevel(hdr_scene, clamp_sampler, uv - offset, 0.0).rgb;
    let right = textureSampleLevel(hdr_scene, clamp_sampler, uv + offset, 0.0).rgb;
    let candidate = 0.5 * (left + right);
    let outlier = abs(edge_light(candidate) - (hi + lo) * 0.5);
    let weight = smoothstep(contrast, contrast * 2.0, range)
        * (1.0 - smoothstep(0.45 * range, 0.72 * range, outlier));
    return mix(center, candidate, 0.57 * weight);
}

@fragment
fn fs_main(in: FullscreenOut) -> @location(0) vec4<f32> {
    return tonemap(in);
}

// Scenery retains the previous frame's weather, glass, glare and bloom.
@fragment
fn fs_dials(in: FullscreenOut) -> @location(0) vec4<f32> {
    if (textureLoad(hdr_scene, vec2<i32>(in.clip.xy), 0).a >= 0.0) {
        discard;
    }
    return tonemap(in);
}

fn tonemap(in: FullscreenOut) -> vec4<f32> {
    let coord = clamp(
        vec2<i32>(in.clip.xy),
        vec2<i32>(0),
        vec2<i32>(textureDimensions(hdr_scene)) - vec2<i32>(1),
    );
    let texel = textureLoad(hdr_scene, coord, 0);
    let hdr = texel.rgb;
    if (u_atmo.viewport_and_flags.w < 0.5) {
        return vec4<f32>(encode_srgb(hdr), 1.0);
    }
    let bloom = textureSampleLevel(bloom_tex, clamp_sampler, in.uv, 0.0).rgb;
    var scene = hdr;
    if (u_atmo.cam_vel_and_quality.w > 0.5) {
        scene = resolve_silhouette(in.uv, scene);
    }
    let combined = max(scene + bloom * 0.11, vec3<f32>(0.0));

    let daylight = clamp(u_atmo.observer_and_time.w, 0.0, 1.0);
    let auto_lift = mix(1.12, 1.0, daylight);
    let eye = textureLoad(eye_tex, vec2<i32>(0), 0).r;
    let exposure = exp2(u_atmo.wind_and_post.w + eye) * auto_lift * BASE_EXPOSURE;
    // Use one exposure curve across clear gaps and weather transitions.
    // Retain the local colour contrast of the orthophotography in the toe.
    let exposed = combined * exposure;
    // By day a camera gives scenery a steeper curve than this: sunlit cloud comes close to
    // white and shade is deeper. Dials, the cabin and the night keep the gentle one.
    let outside = clamp(texel.a, 0.0, 1.0);
    let camera = outside * daylight;
    var mapped = mix(film_shoulder(exposed, 0.45 * camera), agx_tonemap(exposed), 0.28);
    let depth = dot(mapped, vec3<f32>(0.2126, 0.7152, 0.0722));
    mapped *= mix(1.0, mix(0.66, 1.0, smoothstep(0.0, 0.36, depth)), camera);

    let luma = dot(mapped, vec3<f32>(0.2126, 0.7152, 0.0722));
    // In the dark the eye loses colour before it loses shape. Lamps and dials keep theirs.
    let brightest = max(mapped.r, max(mapped.g, mapped.b));
    let dark = outside * (1.0 - daylight) * (1.0 - smoothstep(0.03, 0.20, brightest));
    let colour = mix(vec3<f32>(luma) * vec3<f32>(0.90, 0.99, 1.18), mapped, 1.04 - 0.62 * dark);
    mapped = clamp(colour, vec3<f32>(0.0), vec3<f32>(1.0));
    let centered = in.uv - vec2<f32>(0.5);
    let vig = 1.0 - dot(centered, centered) * 0.04;
    return vec4<f32>(encode_srgb(mapped * vig), 1.0);
}
