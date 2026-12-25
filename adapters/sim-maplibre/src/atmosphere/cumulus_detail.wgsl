// Detail on the simulated cumulus that is too small for the simulation.

// Farthest that a bud reaches out of the surface, and deepest cut into it, in shape units.
const BUD_REACH: f32 = 0.055;
const BUD_DEPTH: f32 = 0.26;

struct Parcel {
    shape: f32,
    water: f32,       // share of the undiluted extinction
    band: vec2<f32>,  // shape at the edge and at full density
    relief: f32,
};

// Buds on the face of a cloud, with smaller buds on them. Below the base sinking air hangs
// in shreds, which are buds turned inside out.
// The second value tears thin vapour into shreds. It only counts near the eye.
fn cumulus_buds(q: vec3<f32>, h: f32, width: f32) -> vec2<f32> {
    if (width >= 122.0) { return vec2<f32>(0.0, 1.0); }
    var shreds = 1.0;
    let a = textureSampleLevel(detail_3d, repeat_sampler, q / 1024.0, 0.0);
    let rise = smoothstep(0.0, 0.07, h);
    let sink = -0.75 * (1.0 - rise);
    let wide = vec2<f32>(1.0) - smoothstep(vec2<f32>(27.0, 12.0), vec2<f32>(122.0, 64.0), vec2<f32>(width));
    var shape = dot(wide * vec2<f32>(0.100, 0.060), rise * (a.gb - vec2<f32>(0.48)) + sink * (a.br - vec2<f32>(0.48)));
    if (width < 62.0) {
        let curl = (a.gba - vec3<f32>(0.47)) * 16.0;
        let b = textureSampleLevel(detail_3d, repeat_sampler, (q.zxy + curl) / 256.0, 0.0);
        let coarse = 1.0 - smoothstep(10.0, 62.0, width);
        let fine = 1.0 - smoothstep(5.0, 28.0, width);
        let buds = rise * (b.rga - vec3<f32>(0.48, 0.48, 0.5)) + sink * (b.gba - vec3<f32>(0.48, 0.48, 0.5));
        shape += dot(buds, vec3<f32>(0.050 * coarse, 0.042 * fine, 0.020 * fine));
        if (width < 20.0) {
            let c = textureSampleLevel(detail_3d, repeat_sampler, (q.yzx + b.gba * 9.0) / 128.0, 0.0);
            shape += (1.0 - smoothstep(3.7, 20.0, width)) * rise
                * dot(c.rgb - vec3<f32>(0.48), vec3<f32>(0.032, 0.029, 0.019));
            let tear = 0.55 * b.g + 0.45 * c.g;
            shreds = mix(1.9 * smoothstep(0.36, 0.66, tear), 1.0, smoothstep(6.0, 20.0, width));
        }
    }
    return vec2<f32>(shape, shreds);
}

// Slow waves that bend every copy of the simulated cloud differently. They repeat with the
// period of the noise volumes.
fn cumulus_bend(q: vec3<f32>) -> vec3<f32> {
    const TURNS: f32 = 6.2831853 / 65536.0;
    return sin(q.yzx * (71.0 * TURNS) + 1.7) + 0.6 * sin(q.zxy * (127.0 * TURNS) + 4.1);
}

// Share of a distant cloud that still stands out from the haze in front of it.
fn cumulus_contrast(distance_m: f32, altitude: f32) -> f32 {
    let clear = exp(-cloud_haze(mist_weight()) * haze_column(altitude) * distance_m);
    return smoothstep(0.008, 0.05, clear) * (1.0 - smoothstep(72000.0, 88000.0, distance_m));
}

// `p` is relative to the eye, `q` in the air that carries the cloud, `h` a share of the layer.
fn cumulus_parcel(p: vec3<f32>, q: vec3<f32>, up_m: f32, h: f32, width: f32, detail: f32) -> Parcel {
    let edge = density_band(width, true);
    var parcel = Parcel(-0.6, 0.0, edge, 0.0);
    if (!cumulus_near(p, up_m)) { return parcel; }
    // Bend every copy differently, but leave the common base alone.
    var bend = vec3<f32>(0.0);
    if (detail > 0.0) {
        bend = cumulus_bend(q) * vec3<f32>(34.0, 34.0, 20.0) * smoothstep(0.0, 0.10, h);
    }
    let cloud = cumulus_shape(p + vec3<f32>(bend.xy, 0.0), up_m + bend.z, width);
    parcel.shape = cloud.x;
    parcel.water = mix(0.25, 1.0, cloud.y) * cumulus_contrast(length(p), cloud_height(p));
    if (detail <= 0.0 || cloud.x <= -BUD_REACH || cloud.x >= BUD_DEPTH) { return parcel; }
    // Air rises in some places, mostly near the top, and gives the cloud a firm face with
    // strong buds. Elsewhere it mixes with dry air, and the edge is soft, thin and smooth.
    let vigour = cloud_noise((q.yzx + 97.0) / 3072.0).r + 0.30 * (h - 0.30);
    let rising = smoothstep(0.20, 0.52, vigour);
    let buds = cumulus_buds(q, h, width);
    var swell = detail * mix(0.77, 1.68, rising) * buds.x * smoothstep(-0.10, -0.02, cloud.x);
    // Buds bulge outwards and meet in shallow creases. A deep one would be a hole in the face.
    swell *= select(1.0, mix(1.0, 0.42, rising), swell < 0.0);
    // The rim is ragged where the face behind it is smooth.
    swell *= 1.0 + 0.6 * (1.0 - smoothstep(0.0, 0.07, cloud.x));
    // Small clouds are shreds without a body for buds to grow from.
    swell *= mix(0.35, 1.0, smoothstep(0.35, 0.95, cloud.z));
    swell = min(swell, max(0.0, 1.2 * (cloud.x + BUD_REACH)));
    parcel.shape += swell;
    let body = max(rising, smoothstep(0.06, 0.20, cloud.x));
    parcel.water *= mix(0.35 * buds.y, 1.0, body);
    // Thin vapour fades out over tens of metres. With a sharp edge it would look like glass
    // from nearby. Only a firm top may end within a few metres.
    let firm = smoothstep(0.24, 0.50, vigour);
    let fade = max((edge.y - edge.x) * mix(1.7, 0.60, firm), mix(0.095, 0.025, firm));
    let middle = 0.5 * (edge.x + edge.y);
    parcel.band = vec2<f32>(max(middle - 0.5 * fade, edge.x - 0.02), middle + 0.62 * fade);
    // A crease between two buds stays pale. Light that wanders through them fills it.
    parcel.relief = clamp(0.35 * swell, -0.02, 0.04);
    return parcel;
}
