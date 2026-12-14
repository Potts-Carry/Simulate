//! Numeric probes run the production WGSL, including the adaptive cursor.

use std::error::Error;

use super::{CLOUDS_RAYMARCH_SHADER, CLOUDS_TEMPORAL_SHADER};
use crate::tests::shader_math::check;

#[test]
fn both_checkerboard_parities_reach_both_ends_of_view_and_sun_steps() -> Result<(), Box<dyn Error>>
{
    check(
        CLOUDS_RAYMARCH_SHADER,
        r"
        let grid = march_grid(vec2<f32>(2400.0, 12200.0), false, false);
        for (var parity = 0u; parity < 2u; parity++) {
            let pixel = vec2<u32>(44u + parity, 120u);
            var lo = vec4<f32>(1.0);
            var hi = vec4<f32>(0.0);
            var mean = vec4<f32>(0.0);
            for (var n = 0u; n < 1024u; n++) {
                let j = ray_jitter(pixel, f32(2u * n + 2u - parity), true);
                var c = march_start(grid, j);
                let shift = c.cell + 0.5;
                c.t = 5000.0;
                c.cell = grid.cells * 0.5;
                let a = march_step(grid, c, 4u, j);
                c.through = c.t + 20.0;
                let b = march_step(grid, c, 4u, j);
                if (!a.probe || a.bisect || b.probe) { return 1u; }
                let sun = sun_offset(36.0, scatter_phase(j, 0u), 2u) / 36.0;
                let phases = vec4<f32>((a.distance - c.t) / (a.end - c.t),
                    (b.distance - c.t) / (b.end - c.t), sun, shift);
                lo = min(lo, phases);
                hi = max(hi, phases);
                mean += phases / 1024.0;
            }
            if (any(lo > vec4<f32>(0.012)) || any(hi < vec4<f32>(0.988))) { return 2u; }
            if (any(lo < vec4<f32>(0.0)) || any(hi > vec4<f32>(1.0))) { return 3u; }
            if (any(abs(mean - 0.5) > vec4<f32>(0.012))) { return 4u; }
        }",
    )
}

#[test]
fn shifted_grid_and_probe_offset_together_cover_four_distinct_quarters()
-> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
        r"
        let linear = vec4<f32>(1.0, 0.0, 0.0, 0.0);
        let g = MarchGrid(vec2<f32>(2000.0, 12000.0), linear, 10.0, 25.0, true, false);
        var view = 0u;
        var sun = 0u;
        for (var k = 0u; k < 4u; k++) {
            let offset = vec2<u32>(k & 1u, k >> 1u);
            let frame = 2u - (offset.x ^ offset.y);
            let j = ray_jitter(vec2<u32>(44u, 120u) + offset, f32(frame), true);
            let start = march_start(g, j);
            let first = march_step(g, start, 0u, j);
            let c = march_advance(start, first, 0.0);
            // The second cell has full width independent of the shift.
            let s = march_step(g, c, 1u, j);
            if (!first.probe || !s.probe) { return 1u; }
            let phase = fract((s.distance - g.span.x) / 1000.0);
            view |= 1u << u32(4.0 * phase);
            sun |= 1u << u32(4.0 * scatter_phase(j, 0u));
        }
        if (view != 15u || sun != 15u) { return 2u; }",
    )
}

#[test]
fn oblique_cumulus_flanks_refine_inside_the_original_view_budget() -> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
        r"
        // Translate an opaque flank across several old shell boundaries.
        for (var trial = 0u; trial < 96u; trial++) {
            let high = (trial & 1u) != 0u;
            let g = march_grid(vec2<f32>(2400.0, 12200.0), high, false);
            if (ceil(g.budget) > select(34.0, 60.0, high)) { return 1u; }
            let wall = 3000.0 + 150.0 * f32(trial / 2u);
            let j = ray_jitter(vec2<u32>(trial, 82u), f32(trial), false);
            var c = march_start(g, j);
            var trans = 1.0;
            var hit = false;
            var steps = 0u;
            var committed = g.span.x;
            for (var i = 0u; i < u32(ceil(g.budget)) && trans >= 0.008; i++) {
                let s = march_step(g, c, i, j);
                if (s.distance < c.t || s.distance > s.end || s.end > g.span.y) { return 2u; }
                let sigma = select(0.0, 0.025, s.distance >= wall);
                let next = march_advance(c, s, sigma);
                if (next.t < committed) { return 3u; }
                if (s.probe && sigma > 0.0) {
                    hit = true;
                    if (next.t > s.distance) { return 4u; }
                }
                if (!s.probe) {
                    if (sigma > 0.0) {
                        if (next.t - c.t > 65.1) { return 5u; }
                        if (steps > 0u && c.t != committed) { return 6u; }
                        trans *= exp(-sigma * (next.t - c.t));
                        steps++;
                    }
                    committed = next.t;
                }
                c = next;
            }
            if (!hit || steps < 3u || trans >= 0.008) { return 7u; }
            if (c.t > wall + 320.0) { return 8u; }
        }",
    )
}

#[test]
fn a_short_exit_cell_still_searches_back_to_the_last_clear_probe() -> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
        r"
        // A short final cell (81 m) follows a 648 m cell sampled near
        // its start. The visible wall lies between those two probes.
        let linear = vec4<f32>(1.0, 0.0, 0.0, 0.0);
        let g = MarchGrid(vec2<f32>(2400.0, 12200.0), linear, 15.125, 28.0, false, false);
        let j = vec2<f32>(0.025, 0.25);
        let wall = 11570.0;
        var c = march_start(g, j);
        var trans = 1.0;
        var found = false;
        for (var i = 0u; i < u32(g.budget) && c.t < g.span.y; i++) {
            let s = march_step(g, c, i, j);
            let sigma = select(0.0, 0.025, s.distance >= wall);
            let next = march_advance(c, s, sigma);
            if (s.probe && sigma > 0.0) { found = true; }
            if (!s.probe && sigma > 0.0) {
                if (!found || next.t - c.t > 65.1) { return 1u; }
                if (trans == 1.0 && s.distance > wall + 65.1) { return 2u; }
                trans *= exp(-sigma * (next.t - c.t));
                if (trans < 0.008) { break; }
            }
            c = next;
        }
        if (trans >= 0.008) { return 3u; }",
    )
}

#[test]
fn a_translucent_interval_and_its_lighting_keep_the_full_optical_weight()
-> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
        r"
        let medium = vec4<f32>(0.00002, 0.4, 0.0, 1.0);
        for (var mode = 0u; mode < 4u; mode++) {
            let g = march_grid(vec2<f32>(0.0, 48000.0), (mode & 1u) != 0u, mode >= 2u);
            let j = vec2<f32>(0.22, 0.89);
            var c = march_start(g, j);
            var trans = 1.0;
            var sample = Scatter();
            for (var i = 0u; i < u32(ceil(g.budget)) && c.t < g.span.y; i++) {
                let s = march_step(g, c, i, j);
                let next = march_advance(c, s, medium.x);
                if (s.probe || next.t <= c.t || next.t > g.span.y) { return 1u; }
                let out = trans * exp(-medium.x * (next.t - c.t));
                sample = accumulate(sample, medium, s.distance, trans - out, j.x);
                trans = out;
                c = next;
            }
            if (c.t != g.span.y || abs(trans - exp(-0.96)) > 0.00001) { return 2u; }
            if (abs(sample.weight + trans - 1.0) > 0.00001) { return 3u; }
            if (sample.distance <= 0.0 || sample.distance >= g.span.y) { return 4u; }
        }",
    )
}

#[test]
fn a_wisp_can_give_way_to_empty_air_and_another_surface() -> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
        r"
        let g = march_grid(vec2<f32>(2400.0, 12200.0), false, false);
        let phase = vec2<f32>(0.45, 0.5);
        var c = march_start(g, phase);
        var wisp = false;
        var gap = false;
        var wall = false;
        var integrated = c.t;
        for (var i = 0u; i < u32(ceil(g.budget)) && !wall; i++) {
            let s = march_step(g, c, i, phase);
            let thin = s.distance >= 3600.0 && s.distance < 4000.0;
            let dense = s.distance >= 6500.0;
            let sigma = select(select(0.0, 0.0002, thin), 0.025, dense);
            if (!s.probe) {
                if (c.t < integrated) { return 1u; }
                integrated = s.end;
                wisp = wisp || thin;
                wall = dense;
            } else if (wisp && sigma == 0.0 && !s.bisect) {
                gap = true;
            }
            c = march_advance(c, s, sigma);
        }
        if (!wisp || !gap || !wall) { return 2u; }",
    )
}

#[test]
fn sunlight_skips_only_the_clear_gap_between_separate_decks() -> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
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
        for (var tier = 0u; tier < 2u; tier++) {
            let high = tier > 0u;
            let start = select(110.0, 10500.0, high);
            let end = select(780.0, 13000.0, high);
            let a = sun_grid(high, true, start);
            let b = sun_grid(high, true, mix(start, end, 0.5));
            let c = sun_grid(high, true, end);
            if (a.extra != 1.0 || abs(b.extra - 0.5) > 1e-6 || c.extra != 0.0) { return 6u; }
            if (a.detail != 1.0 || c.detail != 0.0 || c.steps != 4u + 2u * tier) { return 7u; }
        }",
    )
}

#[test]
fn a_close_wisp_cannot_flash_with_the_whole_lighting_weight() -> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
        r"
        let wisp = Scatter(vec4<f32>(0.001), 110.0, 0.02);
        let cloud = vec4<f32>(0.021);
        let a = accumulate(wisp, cloud, 160.0, 0.18, 0.0);
        let b = accumulate(wisp, cloud, 160.0, 0.18, 0.99);
        if (a.distance != b.distance || any(a.medium != b.medium)) { return 1u; }
        if (abs(a.distance - 155.0) > 0.001 || abs(a.weight - 0.2) > 1e-6) { return 2u; }
        if (abs(a.medium.x - 0.019) > 1e-6) { return 3u; }
        if (separate_wisp(wisp, 160.0) || !separate_wisp(wisp, 400.0)) { return 4u; }
        // A distant reservoir must select real positions on either side of a gap.
        let distant = Scatter(wisp.medium, 3200.0, wisp.weight);
        if (accumulate(distant, cloud, 6000.0, 0.18, 0.99).distance != 3200.0) { return 5u; }
        if (accumulate(distant, cloud, 6000.0, 0.18, 0.0).distance != 6000.0) { return 6u; }
        if (abs(scatter_threshold(3u, 0.0) * 3.0 - 1.0) > 1e-6) { return 7u; }
        if (scatter_threshold(3u, 2400.0) != 0.5 || scatter_threshold(4u, 0.0) != 0.25) {
            return 8u;
        }",
    )
}

#[test]
fn opacity_cutoff_preserves_source_energy_flash_and_depth() -> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_RAYMARCH_SHADER,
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
fn packed_rays_round_trip_on_odd_and_even_rows_across_phase_wrap() -> Result<(), Box<dyn Error>> {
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

#[test]
fn close_clouds_keep_the_same_filter_width_on_both_parities_and_full_frames()
-> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        for (var mode = 0u; mode < 3u; mode++) {
            let staggered = mode > 0u;
            let extra = mode == 2u;
            let w = ring_weights(staggered, extra);
            let inner = select(12.0, 4.0, staggered);
            let sum = inner + select(w.x, 0.0, extra) + 4.0 * (w.y + w.z);
            // Sum squared offsets along one axis over each fourfold rotation.
            let central = select(8.0, select(4.0, 2.0, extra), staggered);
            let outer = select(8.0 * w.y + 16.0 * w.z, 10.0 * (w.y + w.z), extra);
            if (abs((central + outer) / sum - 1.5) > 1e-6) { return 1u; }
            if (staggered && sum != 8.0) { return 2u; }
            // A single valid tap at a foreground edge must retain its color,
            // including when the center was absent from the packed half.
            let cloud = vec4<f32>(0.25, 0.5, 0.75, 0.0);
            let center = select(cloud, vec4<f32>(-1.0), extra);
            var m: Moments;
            add_tap(&m, center, 0.1, 4.0);
            add_tap(&m, BLOCKED_CLOUD, -1.0, 1.0);
            if (extra) { add_tap(&m, cloud, 0.1, w.z); }
            if (any(ring_mean(m, center, w.x) != cloud)) { return 3u; }
        }",
    )
}

#[test]
fn newly_clear_sky_sheds_history_after_translation_but_keeps_it_on_turns()
-> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        if (cleared_sky(0.0, 1.0) != 0.0 || cleared_sky(2.0, 0.99) != 0.0) { return 1u; }
        if (cleared_sky(116.0, 0.99) != 1.0) { return 2u; }
        if (cleared_sky(116.0, 0.50) != 0.0) { return 3u; }
        if (abs(cleared_sky(36.0, 0.99) - 0.5) > 1e-6) { return 4u; }",
    )
}

#[test]
fn stochastic_edges_accumulate_but_foreground_and_unrelated_history_do_not()
-> Result<(), Box<dyn Error>> {
    check(
        CLOUDS_TEMPORAL_SHADER,
        r"
        let sky = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        let wall = vec4<f32>(0.6, 0.7, 0.8, 0.0);
        var taps: Moments;
        add_tap(&taps, sky, -1.0, 4.0);
        add_tap(&taps, vec4<f32>(-1.0), 0.0, 4.0);
        if (taps.weight != 0.0) { return 1u; }
        add_tap(&taps, sky, 0.0, 4.0);
        let stale = resolve_history(taps, sky, wall, 0.0, 0.98);
        if (any(stale != sky)) { return 2u; }
        let wisp = mix(sky, wall, 0.25);
        let stationary = resolve_history(taps, sky, wisp, 0.0, 0.98);
        let moving = resolve_history(taps, sky, wisp, 1.0, 0.74);
        if (stationary.a > 0.77 || moving.a < 0.94) { return 3u; }
        add_tap(&taps, wall, 5.0, 4.0);
        if (abs(taps.disparity - 0.8) > 0.00001) { return 4u; }
        let edge = mix(sky, wall, 0.5);
        let kept = resolve_history(taps, edge, wisp, 0.0, 0.98);
        if (abs(kept.a - 0.745) > 0.00001) { return 5u; }
        let hole = mix(wall, BLOCKED_CLOUD, 0.1);
        if (any(resolve_history(taps, sky, hole, 0.0, 0.98) != edge)) { return 6u; }
        let gain = vec2<f32>(0.1);
        if (any(restore_detail(edge, gain, sky, hole, wall, wall) != edge)) { return 7u; }
        if (any(restore_detail(edge, gain, edge, edge, edge, edge) != edge)) { return 8u; }
        ",
    )
}
