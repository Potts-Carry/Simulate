// Meters the scenery in view and moves the eye's exposure towards it.

@group(0) @binding(0) var<uniform> u_atmo: AtmosphereUniform;
@group(0) @binding(1) var hdr_scene: texture_2d<f32>;
@group(0) @binding(2) var held: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    return vec4<f32>(uv * 2.0 - vec2<f32>(1.0), 0.0, 1.0);
}

const TAPS: vec2<i32> = vec2<i32>(32, 18);
// Average log2 luminance of a sunlit landscape under a blue sky.
const DAY_KEY_EV: f32 = -2.6;
// The eye follows a change in light only part of the way, so a storm still looks
// darker than a clear day and night never turns into day.
const FOLLOW: f32 = 0.45;
// Exposed luminance of the brightest tenth or so of the picture. Whatever is brighter
// loses its shape near white, as it would on film.
const HIGHLIGHT: f32 = 0.55;
// A mean of high order follows the brightest parts and depends little on their size.
const HIGHLIGHT_ORDER: f32 = 6.0;

// An invalid sample must not stay in the eye. Test the bits, since a compiler may assume
// that a comparison never sees one.
fn is_finite(x: f32) -> bool {
    return (bitcast<u32>(x) & 0x7f800000u) != 0x7f800000u;
}

// Exposure for a view of a mean log2 luminance `level` whose highlights reach `peak`.
fn wanted_ev(level: f32, peak: f32, day: f32) -> f32 {
    // Night stays night: the eye opens far less for it than for a dark sky by day.
    let open = mix(0.45, 1.25, day);
    let follow = clamp((DAY_KEY_EV - level) * FOLLOW, -0.85, open);
    // Lamps may burn out at night. Sunlit cloud and snow may not by day.
    return mix(follow, min(follow, log2(HIGHLIGHT / peak)), day);
}

@fragment
fn fs_hold() -> @location(0) vec4<f32> {
    return textureLoad(held, vec2<i32>(0), 0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(hdr_scene));
    var sum = vec2<f32>(0.0);
    var bright = 0.0;
    for (var y = 0; y < TAPS.y; y++) {
        for (var x = 0; x < TAPS.x; x++) {
            let at = (vec2<f32>(f32(x), f32(y)) + 0.5) / vec2<f32>(TAPS);
            let texel = textureLoad(hdr_scene, vec2<i32>(at * vec2<f32>(dims)), 0);
            let off = (at - 0.5) * 2.0;
            // Attention rests around the middle. Alpha is zero on the cockpit.
            let weight = clamp(texel.a, 0.0, 1.0) * (1.0 - 0.38 * min(dot(off, off), 1.6));
            // The sun's disc and its glitter must not close the eye.
            let luma = clamp(dot(texel.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0006, 1.6);
            bright += pow(luma, HIGHLIGHT_ORDER) * weight;
            sum += vec2<f32>(log2(luma), 1.0) * weight;
        }
    }
    let seen = smoothstep(4.0, 40.0, sum.y);
    let level = sum.x / max(sum.y, 1.0);
    let peak = pow(max(bright, 1e-24) / max(sum.y, 1.0), 1.0 / HIGHLIGHT_ORDER);
    let ev = wanted_ev(level, peak, clamp(u_atmo.observer_and_time.w, 0.0, 1.0));
    let last = textureLoad(held, vec2<i32>(0), 0).r;
    if (!is_finite(ev)) { return vec4<f32>(select(0.0, last, is_finite(last)), 0.0, 0.0, 1.0); }
    // After a cut there is nothing to adapt from. With no scenery in view, assume daylight.
    if (u_atmo.eye.x >= 1.0 || !is_finite(last)) { return vec4<f32>(ev * seen, 0.0, 0.0, 1.0); }
    // The eye holds while the pilot reads the panel, and a flash is over before it reacts.
    let cells = u_atmo.field.cells;
    let flash = max(u_atmo.wind_and_post.z, max(cells[0].radii.w, cells[1].radii.w));
    let share = u_atmo.eye.x * seen * select(1.0, 0.06, flash > 0.0);
    return vec4<f32>(mix(last, ev, share), 0.0, 0.0, 1.0);
}
