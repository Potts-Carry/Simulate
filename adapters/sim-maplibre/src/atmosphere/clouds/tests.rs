use super::{CLOUDS_TEMPORAL_SHADER, MarchMode, march_shader};
use crate::tests::shader_math::check;

#[test]
fn march_and_history_shaders_validate_without_a_display() -> Result<(), String> {
    for mode in [
        MarchMode::General,
        MarchMode::Stratiform,
        MarchMode::Cumuliform,
        MarchMode::Cyclone,
    ] {
        crate::tests::validate_shader(&march_shader(mode))?;
    }
    crate::tests::validate_shader(CLOUDS_TEMPORAL_SHADER)?;
    Ok(())
}

#[test]
fn resolved_detail_stops_at_the_first_light_or_transmittance_bound()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        let color = vec4<f32>(0.5, 0.625, 0.25, 0.125);
        let lo = vec4<f32>(0.0);
        let hi = vec4<f32>(1.0);
        let change = vec4<f32>(0.25, 0.0, 0.125, -0.25);
        let limited = restore_detail(color, change, lo, hi);
        if (any(limited != color + 0.5 * change)) { return 1u; }
        let ceiling = vec4<f32>(0.5625, color.g, 1.0, 1.0);
        if (any(restore_detail(color, change, lo, ceiling) != color + 0.25 * change)) { return 2u; }
        if (any(restore_detail(color, change, color, hi) != color)) { return 3u; }
        if (any(restore_detail(color, lo, color, color) != color)) { return 4u; }
        if (any(restore_detail(color, 0.25 * change, lo, hi) != color + 0.25 * change)) { return 5u; }
        ",
    )
}

// Each frame sharpens the picture of the last one, so what sharpening lets through builds
// up. Dither from one pixel to the next must not pass. Real detail a few pixels wide must.
#[test]
fn sharpening_a_fine_history_ignores_dither_between_pixels()
-> Result<(), Box<dyn std::error::Error>> {
    let source = CLOUDS_TEMPORAL_SHADER.replace(
        "textureSampleLevel(clouds_prev, clamp_sampler, ",
        "striped(",
    ) + r"
        var<private> period: f32;
        fn stripe(texel: f32) -> f32 {
            return 0.5 + 0.25 * cos(6.2831853 * texel / period);
        }
        // Filter between the centres of texels as the sampler does.
        fn striped(uv: vec2<f32>, level: f32) -> vec4<f32> {
            let at = uv.x * 64.0 - 0.5;
            return vec4<f32>(mix(stripe(floor(at)), stripe(floor(at) + 1.0), fract(at)));
        }
        fn passed(width: f32, fine: bool) -> f32 {
            period = width;
            let uv = vec2<f32>(20.5 / 64.0, 0.5);
            return abs(history_detail(striped(uv, 0.0), uv, vec2<f32>(64.0), fine).r) / 0.25;
        }
    ";
    check(
        &source,
        r"
        if (passed(2.0, true) > 0.01) { return 1u; }
        if (passed(5.0, true) < 0.40) { return 2u; }
        // Broad shading is not detail.
        if (passed(40.0, true) > 0.05) { return 3u; }
        // The same dither passes the sharpening of a history no finer than its rays, which
        // averages neighbouring rays first.
        if (passed(2.0, false) < 0.5) { return 4u; }
        ",
    )
}

// A finer history learns most from rays that land in the middle of a pixel, and the rays
// have to reach every part of a texel in turn for that.
#[test]
fn shifted_rays_cover_their_texel_and_the_closest_speaks_loudest()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        if (ray_nearness(vec2<f32>(0.0)) != 1.0) { return 1u; }
        if (ray_nearness(vec2<f32>(0.5)) > 0.35) { return 2u; }
        var seen = 0u;
        var sum = vec2<f32>(0.0);
        for (var i = 0u; i < 32u; i++) {
            let at = ray_shift(i);
            if (any(abs(at) > vec2<f32>(0.5))) { return 3u; }
            let cell = vec2<u32>(floor((at + 0.5) * 3.999));
            seen |= 1u << (cell.x + 4u * cell.y);
            sum += at;
        }
        if (seen != 0xffffu) { return 4u; }
        if (any(abs(sum / 32.0) > vec2<f32>(0.06))) { return 5u; }
        ",
    )
}

// The compute probes do not compile the fragment entry point. A backend
// can accept those probes but fail to specialize the actual draw.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn all_march_pipelines_compile_for_the_render_backend() -> Result<(), Box<dyn std::error::Error>> {
    let gpu = crate::tests::gpu::validation_gpu()?;
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let _pipelines = super::CloudsPipelines::new(&gpu.device);
    if let Some(error) = pollster::block_on(scope.pop()) {
        return Err(error.into());
    }
    Ok(())
}

#[test]
fn cloud_history_never_crosses_the_outline_of_the_aircraft()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        // Open sky the tail has just left, and the nose moving onto open sky.
        if (!outline_crossed(NEAR_OBJECT_M, 45.0, NEAR_OBJECT_M)) { return 1u; }
        if (!outline_crossed(45.0, 45.0, NEAR_OBJECT_M)) { return 2u; }
        // Along the fuselage, and across open sky.
        if (outline_crossed(45.0, 38.0, 60.0)) { return 3u; }
        if (outline_crossed(NEAR_OBJECT_M, NEAR_OBJECT_M, NEAR_OBJECT_M)) { return 4u; }
        ",
    )
}

#[test]
fn forward_flight_releases_nearby_fog_even_at_zero_screen_motion()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        // Rotation alone, a 12 m advance into a 20 m column, and the
        // same advance relative to a distant cloud.
        if (column_advance(80.0, 0.8, 100.0) > 1e-6) { return 0u; }
        if (column_overlap(column_advance(32.0, 1.0, 20.0)) != 0.0) { return 1u; }
        if (column_overlap(column_advance(2012.0, 1.0, 2000.0)) != 1.0) { return 2u; }
        let partial = column_overlap(column_advance(52.0, 1.0, 40.0));
        if (partial <= 0.0 || partial >= 1.0) { return 3u; }
        if (abs(column_overlap(column_advance(28.0, 1.0, 40.0)) - partial) > 1e-6) { return 4u; }
        // A turn keeps its history. An opaque bank revealed behind
        // passing mist must shed it even at very small parallax.
        if (translation_limit(0.0, 300.0) != 1.0) { return 5u; }
        let cruise = translation_limit(2.0, 300.0);
        if (abs(2.0 * cruise / (1.0 - cruise) - 32.0) > 1e-4) { return 6u; }
        if (translation_limit(5.0, 300.0) >= cruise) { return 7u; }
        if (translation_limit(100.0, 300.0) != 0.84) { return 8u; }
        let far = translation_limit(2.0, 4000.0);
        if (abs(2.0 * far / (1.0 - far) - 64.0) > 1e-3) { return 9u; }
        ",
    )
}

#[test]
fn reconstruction_tracks_the_light_and_releases_newly_clear_sky()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        let clear = vec4<f32>(0.0);
        let solid = vec4<f32>(1.0);
        // The near ray is half as opaque. Missing and blocked taps carry
        // no weight. (0.5 + 1) / (0.5 / 1 + 1 / 4) = 2 km.
        let taps = vec4<f32>(1.0, 4.0, 0.0, -0.001);
        let alpha = vec4<f32>(0.5, 1.0, 0.0, 0.0);
        let gap = neighbourhood_depth(taps, alpha, 0.0, 2.0, false);
        if (abs(gap - 2.0) > 1e-5) { return 0u; }
        // A primary contributes a quarter of the reconstructed light.
        let center = neighbourhood_depth(vec4<f32>(3.0), solid, 1.0, 1.0, true);
        if (abs(center - 2.0) > 1e-5) { return 1u; }
        if (neighbourhood_depth(clear, clear, 0.0, 0.0, true) != 0.0) { return 2u; }
        if (edge_visibility(clear, 0.0) != 0.0) { return 3u; }
        if (edge_visibility(clear, 1.0) != 1.0) { return 4u; }
        if (edge_visibility(vec4<f32>(0.0, 1.0, 0.0, 0.0), 0.0) != 1.0) { return 5u; }
        if (clear_air_history(0.0, 1.0) != 1.0) { return 6u; }
        if (clear_air_history(8.0, 0.0) != 1.0) { return 7u; }
        let moving = clear_air_history(8.0, 1.0);
        if (moving >= 0.2 || moving <= 0.0) { return 8u; }
        if (clear_air_history(2.0, 0.95) <= moving) { return 9u; }
        // Both halfway cases round to even. Preserve small extinction
        // values and carry the last fraction bit into the next exponent.
        let unit = 1.0 / 1024.0;
        let tiny = 1.0 / 16777216.0;
        let test = vec4<f32>(1.0 + 0.5 * unit, 1.0 + 1.5 * unit, 1.75 * tiny, 2.0 - 0.25 * unit);
        let rounded = vec4<f32>(1.0, 1.0 + 2.0 * unit, 2.0 * tiny, 2.0);
        if (any(round_history(test) != rounded)) { return 10u; }
        if (any(round_history(clear) != clear)) { return 11u; }
        ",
    )
}

#[test]
fn sunlight_skips_only_the_clear_gap_between_separate_decks()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        &march_shader(MarchMode::General),
        r"
        // 100 m remaining in the low ceiling, then 1400 m of clear air.
        let dh = vec2<f32>(100.0, 1500.0);
        let flat = clear_gap(dh, 0.5, 0.0);
        if (any(flat != vec2<f32>(200.0, 2800.0))) { return 1u; }
        let k = 1.5 / 6371000.0;
        let gap = clear_gap(dh, 0.5, k);
        let t = vec2<f32>(gap.x, gap.x + gap.y);
        let height = 0.5 * t + 0.25 * k * t * t;
        if (any(abs(height - dh) > vec2<f32>(0.001))) { return 2u; }
        if (clear_gap(dh.yx, 0.5, k).y != 0.0) { return 3u; }
        if (clear_gap(dh, -0.5, k).y != 0.0) { return 4u; }
        if (clear_gap(dh, 0.05, k).y != 3500.0) { return 5u; }
        if (light_detail(true, 10500.0) != 1.0 || light_detail(true, 13000.0) != 0.0) { return 6u; }
        if (abs(light_detail(true, 11750.0) - 0.5) > 1e-6) { return 7u; }
        if (light_detail(false, 0.0) != 0.0) { return 8u; }",
    )
}

#[test]
fn opacity_cutoff_preserves_source_energy_flash_and_depth() -> Result<(), Box<dyn std::error::Error>>
{
    check(
        &march_shader(MarchMode::General),
        r"
        var previous = 0.0;
        let source = vec3<f32>(1.2, 0.8, 0.4);
        for (var i = 0u; i <= 100u; i++) {
            let trans = 0.0002 * f32(i);
            let w = 1.0 - trans;
            let ray = resolved_cloud(vec4<f32>(source * w, trans), w / 5000.0, 0.4 * w);
            if (abs(ray.distance_m - 5000.0) > 0.002) { return 1u; }
            if (any(abs(ray.color.rgb + source * ray.color.a - source) > vec3<f32>(1e-5))) { return 2u; }
            if (abs(ray.flash + 0.4 * ray.color.a - 0.4) > 0.00001) { return 3u; }
            if (ray.color.a < previous || ray.color.a - previous > 0.0007) { return 4u; }
            if (trans < 0.008 && ray.color.a != 0.0) { return 5u; }
            previous = ray.color.a;
        }",
    )
}

#[test]
fn packed_rays_round_trip_on_odd_and_even_rows_across_phase_wrap()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        for (var width = 852; width <= 853; width++) {
            for (var y = 0; y < 2; y++) {
                let a = row_layout(width, y, 4095);
                let b = row_layout(width, y, 0);
                for (var x = 0; x < width; x++) {
                    let p = packed_column(x, a);
                    let q = packed_column(x, b);
                    if (p < 0 || p >= width || q < 0 || q >= width) { return 1u; }
                    if (screen_column(p, a) != x || screen_column(q, b) != x) { return 2u; }
                    if ((p < a.split) == (q < b.split)) { return 3u; }
                }
            }
        }",
    )
}

// One such value in the history would blacken the sky around it, a texel more every frame.
#[test]
fn values_that_are_no_number_never_enter_the_history() -> Result<(), Box<dyn std::error::Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        // Take the bits from memory, or the compiler refuses to build the values.
        let zero = min(verdict, 0u);
        let infinite = bitcast<f32>(0x7f800000u + zero);
        let nothing = bitcast<f32>(0x7fc00000u + zero);
        if (is_broken(vec4<f32>(0.0, 1.0, 65504.0, 16.0))) { return 1u; }
        if (is_broken(vec4<f32>(-1.0, 1e-30, 3e38, 0.0))) { return 2u; }
        if (!is_broken(vec4<f32>(0.0, infinite, 0.0, 0.0))) { return 3u; }
        if (!is_broken(vec4<f32>(0.0, 0.0, 0.0, -infinite))) { return 4u; }
        if (!is_broken(vec4<f32>(nothing, 0.0, 0.0, 0.0))) { return 5u; }
        ",
    )
}

#[test]
fn ice_fibres_over_a_hurricane_are_not_drawn_out_into_streaks()
-> Result<(), Box<dyn std::error::Error>> {
    check(
        &march_shader(MarchMode::Cyclone),
        r"
        // The ratio of the longest to the shortest side of a small square of noise.
        for (var i = 0; i < 12; i++) {
            let x = 1.5 + 0.5 * f32(i);
            for (var side = 0; side < 2; side++) {
                let spin = f32(2 * side - 1);
                let p = vec2<f32>(x, 0.0);
                let step = 0.01;
                let here = ice_fibres(p, x, spin);
                let u = (ice_fibres(p + vec2<f32>(step, 0.0), x + step, spin) - here) / step;
                let v = (ice_fibres(p + vec2<f32>(0.0, step), x, spin) - here) / step;
                let sum = dot(u, u) + dot(v, v);
                let area = abs(u.x * v.y - u.y * v.x);
                // For sides a and b this is a / b + b / a.
                let shape = sum / area;
                if (shape < 2.0 || shape > 4.0) { return 1u; }
            }
        }
        ",
    )
}
