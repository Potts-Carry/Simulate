//! Smooth C^2 metaball height potential over the draining rivulets behind running drops,
//! wiper bead push ridges, Clear View disc clearing, and 4-channel fluid regime packing.

use sim_render::WindshieldOpticsFrame;

use super::film::GlassFilm;
use super::physics::{smoothstep_f32, surface_airflow_at};
use super::{
    DRY_DROP_MM, DynamicDrop, MicroBead, RAIN_H, RAIN_W, WINDSHIELD_U_SPAN, WINDSHIELD_V_SPAN,
};

const WIPER_PIVOT_GU: f32 = -0.40;
const WIPER_PIVOT_GV: f32 = -0.32;
const WIPER_INNER_G: f32 = 0.11;
const WIPER_ARM_LEN_G: f32 = 0.80;
const CV_CENTER_GU: f32 = -0.12;
const CV_CENTER_GV: f32 = 0.05;
const CV_RADIUS_G: f32 = 0.175;

#[inline]
fn uv_to_g(u: f32, v: f32) -> (f32, f32) {
    ((u - 0.5) * WINDSHIELD_U_SPAN, (0.5 - v) * WINDSHIELD_V_SPAN)
}

#[inline]
fn g_to_uv(gu: f32, gv: f32) -> (f32, f32) {
    (0.5 + gu / WINDSHIELD_U_SPAN, 0.5 - gv / WINDSHIELD_V_SPAN)
}

/// Clears drops/film along the wiper's swept sector in unified canopy `(g_u, g_v)` coordinates
/// and pushes a realistic fraction of displaced water as compact beads along the blade edge.
pub(super) fn apply_wiper_arc(
    drops: &mut [DynamicDrop],
    beads: &mut [MicroBead],
    film: &mut GlassFilm,
    a0: f32,
    a1: f32,
    wetness: f32,
) {
    let lo = a0.min(a1) - 0.05;
    let hi = a0.max(a1) + 0.05;
    for y in 0..RAIN_H {
        let v = (y as f32 + 0.5) / RAIN_H as f32;
        for x in 0..RAIN_W {
            let u = (x as f32 + 0.5) / RAIN_W as f32;
            let (gu, gv) = uv_to_g(u, v);
            let r = (gu - WIPER_PIVOT_GU).hypot(gv - WIPER_PIVOT_GV);
            let ang = (gv - WIPER_PIVOT_GV).atan2(gu - WIPER_PIVOT_GU);
            if (WIPER_INNER_G..=WIPER_ARM_LEN_G).contains(&r) && (lo..=hi).contains(&ang) {
                film.wipe(y * RAIN_W + x, 0.96);
            }
        }
    }
    for (idx, d) in drops.iter_mut().enumerate() {
        let (gu, gv) = uv_to_g(d.u, d.v);
        let r = (gu - WIPER_PIVOT_GU).hypot(gv - WIPER_PIVOT_GV);
        let ang = (gv - WIPER_PIVOT_GV).atan2(gu - WIPER_PIVOT_GU);
        if (WIPER_INNER_G..=WIPER_ARM_LEN_G).contains(&r) && (lo..=hi).contains(&ang) {
            let target_a = if a1 >= a0 {
                hi + 0.014 + 0.010 * (d.seed - 0.5)
            } else {
                (lo - 0.014).max(0.08)
            };
            let push_to_rim = idx.is_multiple_of(4);
            let (nu, nv) = if push_to_rim {
                g_to_uv(
                    WIPER_PIVOT_GU + target_a.cos() * r,
                    WIPER_PIVOT_GV + target_a.sin() * r,
                )
            } else {
                g_to_uv(
                    WIPER_PIVOT_GU + (0.10 + 1.44 * d.seed).cos() * (WIPER_ARM_LEN_G + 0.015),
                    WIPER_PIVOT_GV + (0.10 + 1.44 * d.seed).sin() * (WIPER_ARM_LEN_G + 0.015),
                )
            };
            d.u = nu.clamp(0.02, 0.98);
            d.v = nv.clamp(0.02, 0.98);
            d.d_mm = (1.1 + 1.6 * wetness * d.seed).clamp(0.8, 3.2);
            d.radius = (d.d_mm * 0.001_48).clamp(0.0012, 0.0052);
            d.prev_u = d.u;
            d.prev_v = d.v;
        }
    }
    for b in beads {
        let (gu, gv) = uv_to_g(b.u, b.v);
        let r = (gu - WIPER_PIVOT_GU).hypot(gv - WIPER_PIVOT_GV);
        let ang = (gv - WIPER_PIVOT_GV).atan2(gu - WIPER_PIVOT_GU);
        if (WIPER_INNER_G..=WIPER_ARM_LEN_G).contains(&r) && (lo..=hi).contains(&ang) {
            b.life = 0.0;
        }
    }
}

/// Clears drops and micro-beads inside the heated spinning Clear View Screen disc.
pub(super) fn apply_clear_view_disc(
    drops: &mut [DynamicDrop],
    beads: &mut [MicroBead],
    film: &mut GlassFilm,
) {
    for y in 0..RAIN_H {
        let v = (y as f32 + 0.5) / RAIN_H as f32;
        for x in 0..RAIN_W {
            let u = (x as f32 + 0.5) / RAIN_W as f32;
            let (gu, gv) = uv_to_g(u, v);
            if (gu - CV_CENTER_GU).hypot(gv - CV_CENTER_GV) < CV_RADIUS_G {
                film.wipe(y * RAIN_W + x, 1.0);
            }
        }
    }
    for d in drops {
        let (gu, gv) = uv_to_g(d.u, d.v);
        if (gu - CV_CENTER_GU).hypot(gv - CV_CENTER_GV) < CV_RADIUS_G {
            d.d_mm *= 0.25;
            d.radius *= 0.25;
        }
    }
    for b in beads {
        let (gu, gv) = uv_to_g(b.u, b.v);
        if (gu - CV_CENTER_GU).hypot(gv - CV_CENTER_GV) < CV_RADIUS_G {
            b.life = 0.0;
        }
    }
}

/// Rasterizes additive smooth C^2 metaball potential (`R`), cleared wake (`G`),
/// high-speed sheared liquid sheet (`B`), and speed regime (`A`) into `rgba`.
pub(super) fn rasterize_surface(
    drops: &[DynamicDrop],
    beads: &[MicroBead],
    film: &GlassFilm,
    optics: &WindshieldOpticsFrame,
    phi: &mut [f32],
    rgba: &mut [u8],
) {
    for (height, water) in phi.iter_mut().zip(film.water()) {
        *height = *water;
    }
    let cleared = film.cleared();
    let flow_center = surface_airflow_at(0.5, 0.5, optics);
    let bead_fade = (1.0 - smoothstep_f32(34.0, 58.0, flow_center.v_eff_m_s)).clamp(0.08, 1.0);

    for b in beads {
        splat_metaball(
            phi,
            b.u,
            b.v,
            (b.radius * 1.12).max(0.0017),
            0.34 * bead_fade,
        );
    }
    for d in drops.iter().filter(|d| d.d_mm >= DRY_DROP_MM) {
        splat_drop(phi, d);
    }

    const STEP: usize = 8;
    let cw = RAIN_W / STEP + 1;
    let ch = RAIN_H / STEP + 1;
    let mut grid = vec![(0.0_f32, 0.0_f32); cw * ch];
    for gy in 0..ch {
        let v = ((gy * STEP) as f32 / RAIN_H as f32).min(1.0);
        for gx in 0..cw {
            let u = ((gx * STEP) as f32 / RAIN_W as f32).min(1.0);
            let sf = surface_airflow_at(u, v, optics);
            if let Some(slot) = grid.get_mut(gy * cw + gx) {
                *slot = (sf.sheet_factor, (sf.v_eff_m_s / 44.0).clamp(0.0, 1.0));
            }
        }
    }

    for y in 0..RAIN_H {
        let gy = (y / STEP).min(ch - 1);
        for x in 0..RAIN_W {
            let gx = (x / STEP).min(cw - 1);
            let idx = y * RAIN_W + x;
            let p = phi.get(idx).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let clr = cleared.get(idx).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let (sheet, spd) = grid.get(gy * cw + gx).copied().unwrap_or((0.0, 0.0));
            let base = idx * 4;
            if let Some(px) = rgba.get_mut(base..base + 4) {
                let b0 = (p * 255.0).round() as u8;
                let b1 = (clr * 255.0).round() as u8;
                let b2 = (sheet.clamp(0.0, 1.0) * 255.0).round() as u8;
                let b3 = (spd.clamp(0.0, 1.0) * 255.0).round() as u8;
                px.copy_from_slice(&[b0, b1, b2, b3]);
            }
        }
    }
}

/// Adds one drop. Slow air leaves it round. Fast air flattens it into its own rivulet.
fn splat_drop(phi: &mut [f32], d: &DynamicDrop) {
    let speed = d.vu.hypot(d.vv);
    let flattened = smoothstep_f32(22.0, 48.0, d.weber);
    let head_r = (d.radius * (1.10 - 0.32 * flattened)).max(0.0020);
    let head_w = (0.64 + 0.08 * d.d_mm) * (1.0 - 0.55 * flattened);
    splat_metaball(phi, d.u, d.v, head_r, head_w);
    if speed > 0.035 && d.elong > 1.25 {
        // A tapering neck joins the round head to the rivulet behind it.
        let neck = (d.elong * 0.22).clamp(0.4, 2.2) * d.radius / speed;
        for (back, share) in [
            (0.3, 0.44),
            (0.6, 0.36),
            (0.9, 0.28),
            (1.2, 0.20),
            (1.5, 0.13),
        ] {
            splat_metaball(
                phi,
                d.u - d.vu * neck * back,
                d.v - d.vv * neck * back,
                head_r * (1.0 - 0.28 * back),
                head_w * share,
            );
        }
    }
}

fn splat_metaball(phi: &mut [f32], cu: f32, cv: f32, radius_u: f32, weight: f32) {
    let aspect = WINDSHIELD_U_SPAN / WINDSHIELD_V_SPAN;
    let radius_v = radius_u * aspect;
    let x0 =
        (((cu - radius_u) * RAIN_W as f32).floor() as i32).clamp(0, RAIN_W as i32 - 1) as usize;
    let x1 = (((cu + radius_u) * RAIN_W as f32).ceil() as i32).clamp(0, RAIN_W as i32 - 1) as usize;
    let y0 =
        (((cv - radius_v) * RAIN_H as f32).floor() as i32).clamp(0, RAIN_H as i32 - 1) as usize;
    let y1 = (((cv + radius_v) * RAIN_H as f32).ceil() as i32).clamp(0, RAIN_H as i32 - 1) as usize;
    let inv_rx = 1.0 / radius_u.max(0.0012);
    let inv_ry = 1.0 / radius_v.max(0.0012);

    for y in y0..=y1 {
        let dy = ((y as f32 + 0.5) / RAIN_H as f32 - cv) * inv_ry;
        for x in x0..=x1 {
            let dx = ((x as f32 + 0.5) / RAIN_W as f32 - cu) * inv_rx;
            let r2 = dx * dx + dy * dy;
            if r2 < 1.0
                && let Some(cell) = phi.get_mut(y * RAIN_W + x)
            {
                let k = (1.0 - r2) * (1.0 - r2) * weight;
                *cell = (*cell + k).min(1.0);
            }
        }
    }
}
