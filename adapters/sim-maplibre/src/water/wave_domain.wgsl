// Globe-fixed visual waves wrap at the same 16,384 m as the packed
// Mercator origin. The parallax correction below is view dependent.
fn hash2(cell: vec2<i32>) -> f32 {
    let n = (cell.x * 374761393 + cell.y * 668265263) ^ 0x5bf03635;
    let m = (n ^ (n >> 13)) * 1274126177;
    return f32((m ^ (m >> 16)) & 0xffff) / 65535.0;
}

fn periodic_noise(wp: vec2<f32>, cell_m: f32, period_cells: i32) -> f32 {
    let scaled = wp / cell_m;
    let base = vec2<i32>(floor(scaled));
    let f = fract(scaled);
    let u = f * f * (3.0 - 2.0 * f);
    let c00 = vec2<i32>(((base.x % period_cells) + period_cells) % period_cells, ((base.y % period_cells) + period_cells) % period_cells);
    let c10 = vec2<i32>((c00.x + 1) % period_cells, c00.y);
    let c01 = vec2<i32>(c00.x, (c00.y + 1) % period_cells);
    let c11 = vec2<i32>((c00.x + 1) % period_cells, (c00.y + 1) % period_cells);
    return mix(mix(hash2(c00), hash2(c10), u.x), mix(hash2(c01), hash2(c11), u.x), u.y);
}

struct WaveDomain {
    wp: vec2<f32>,
    warp: vec2<f32>,
    drift: vec2<f32>,
    field: f32,
    gust: f32,
    bubbles: f32,
};

fn wave_domain(p: vec2<f32>, view: vec3<f32>, shore: f32, footprint: f32, lake: bool) -> WaveDomain {
    var wp = draw.water_opt.yz + p * draw.water_opt.w;
    let t = draw.sky_zenith.w;
    let field = periodic_noise(wp, 512.0, 32);
    let gust = periodic_noise(wp + vec2<f32>(372.0, -172.0), 128.0, 128);
    let band = 1.0 - smoothstep(10.0, 64.0, footprint);
    var wavelet = 0.5;
    if (band > 0.0) {
        wavelet = mix(0.5, periodic_noise(wp - vec2<f32>(42.0, 68.0), 32.0, 512), band);
    }
    let aerated = 0.72 * (1.0 - smoothstep(0.4, 6.0, footprint));
    var bubbles = wavelet;
    if (aerated > 0.0) {
        let aeration = periodic_noise(wp + vec2<f32>(0.4, -0.18) * t, 4.0, 4096);
        bubbles = mix(wavelet, aeration, aerated);
    }
    let warp = (vec2<f32>(field, gust) - 0.5) * 57.0 + (wavelet - 0.5) * 12.0;
    let relief = smoothstep(2.0, 36.0, shore) * (1.0 - smoothstep(1.5, 8.0, footprint));
    if (relief > 0.0 && !lake) {
        // Refine the ray intercept on the long swell. The far side of
        // a crest hides part of the trough as the view approaches grazing.
        let offset = view.xy * (relief * draw.water_opt.w / max(view.z, 0.22));
        let height = textureSampleLevel(wave_c0, repeat_sampler, (wp + warp) / 256.0, 0.0).z;
        let probe = wp + warp + offset * clamp(height, -3.8, 3.8);
        let h2 = textureSampleLevel(wave_c0, repeat_sampler, probe / 256.0, 0.0).z;
        wp += offset * clamp(mix(height, h2, 0.67), -3.8, 3.8);
    }
    let drift = vec2<f32>(wavelet, bubbles) - vec2<f32>(0.5);
    return WaveDomain(wp, warp, drift, field, gust, bubbles);
}
