//! In-flight vector chrome drawn over the cockpit while the hub is closed: the scenario
//! takeover banner, the EFB's bezel, header, and buttons, and the spaceflight avionics
//! overlay (`FDAI / Navball`, 3D `Orrery`, `AerospikePlumeVisual`, DSN link, and spacecraft
//! bus telemetry).
//!
//! The EFB map itself is a compositor quad under this overlay, so nothing here fills the
//! map's rectangle: the expanded tablet's bezel is four strips around it.

mod efb_paint;
mod loading_card;

pub use loading_card::{LoadingChrome, flight_chrome_design, hit_loading_action};

use indicate_instrument_scene::{Anchor, HAlign, LayerId, PaintMode, Rgba8, SceneWriter, VAlign};
use sim_render::{FdaiMarkerDir, VectorVertex};

use super::scene::{SceneResult, centre, paint_banner, tessellate};
use super::view::word_wrap::wrap_words;
use super::view::{Palette, glyph_safe};
use crate::cockpit_rig::Performance;
use crate::cockpit_rig::efb_chrome::EfbChrome;
use crate::error::AppSimError;
use crate::flight::SpaceHudChrome;
use efb_paint::paint_efb;

const CHROME_BYTES: usize = 192 * 1024;

/// Draws the optional takeover `banner`, EFB `chrome`, spaceflight `space` HUD, subtle
/// top-left Google 3D Tiles `attribution`, `loading` card and performance overlay.
pub fn tessellate_flight_chrome(
    banner: Option<&str>,
    chrome: Option<&EfbChrome>,
    space: Option<&SpaceHudChrome>,
    attribution: Option<&str>,
    loading: Option<&LoadingChrome>,
    performance: Option<Performance>,
    surface_px: [u32; 2],
) -> Result<Vec<VectorVertex>, AppSimError> {
    let design = flight_chrome_design(chrome, surface_px);
    let [dw, _dh] = design;
    let mut buf = vec![0_u8; CHROME_BYTES];
    let mut w = SceneWriter::new(&mut buf)?;
    w.begin_layer(LayerId::Background)?;
    if let Some(chrome) = chrome {
        paint_efb(&mut w, chrome)?;
    }
    if let Some(space) = space {
        paint_space_chrome(&mut w, space, dw)?;
    }
    if let Some(text) = banner {
        paint_banner(&mut w, text, dw)?;
    }
    if let Some(text) = attribution {
        paint_attribution(&mut w, text, dw)?;
    }
    if let Some(report) = performance {
        paint_performance(&mut w, report, dw, banner.is_some())?;
    }
    if let Some(card) = loading {
        loading_card::paint_loading_card(&mut w, card, design)?;
    }
    w.end_layer(LayerId::Background)?;
    let len = w.finish();
    tessellate(buf.get(..len).unwrap_or_default(), design, surface_px)
}

fn paint_performance(
    w: &mut SceneWriter<'_>,
    report: Performance,
    design_w: f32,
    banner: bool,
) -> SceneResult {
    let p = report.rates;
    let [width, height] = report.size;
    let optical = if report.optical_idle {
        "PREVIEW IDLE"
    } else {
        "ACTIVE"
    };
    let lines = [
        format!("DISPLAY {:5.1} HZ   P95 {:4.1} MS", p.display_hz, p.p95_ms),
        format!("SCENERY {:5.1} HZ   {width}X{height}", p.scenery_hz),
        format!(
            "RETAINED {:.0} PCT   MISSES {:.1} PCT",
            p.retained_pct, p.missed_pct
        ),
        format!("OPTICAL {optical}   {}", report.drs_label()),
    ];
    // Leave the top edge for attribution and shift below the takeover banner.
    let top = if banner { 102.0 } else { 18.0 };
    let panel_w = (design_w - 20.0).clamp(1.0, 342.0);
    let anchor = Anchor {
        h: HAlign::Left,
        v: VAlign::Middle,
    };
    w.fill_color(Rgba8::rgba(6, 14, 25, 202))?;
    w.rect(PaintMode::Fill, 10.0, top, panel_w, 78.0)?;
    for (i, line) in lines.iter().enumerate() {
        let size = ((panel_w - 18.0) / (line.len() as f32 * super::view::ADVANCE_PER_SIZE))
            .clamp(1.0, 10.5);
        w.fill_color(if i == 0 {
            Palette::TITLE
        } else {
            Palette::VALUE
        })?;
        w.text(
            19.0,
            top + 13.5 + i as f32 * 17.0,
            size,
            anchor,
            &glyph_safe(line, 64),
        )?;
    }
    Ok(())
}

/// Renders the required Google 3D Tiles attribution caption at the top-left without
/// harsh truncation, wrapping cleanly across lines if longer than the available width.
pub(super) fn paint_attribution(
    w: &mut SceneWriter<'_>,
    attribution: &str,
    design_w: f32,
) -> SceneResult {
    let lines = wrap_attribution_lines(attribution, design_w);
    if lines.is_empty() {
        return Ok(());
    }
    let top_left = Anchor {
        h: HAlign::Left,
        v: VAlign::Top,
    };
    w.fill_color(Rgba8::rgba(226, 236, 248, 210))?;
    for (idx, line) in lines.iter().enumerate() {
        w.text(10.0, 4.0 + (idx as f32) * 10.0, 7.5, top_left, line)?;
    }
    Ok(())
}

/// Overlays Google 3D Tiles attribution on top of an already-tessellated Hub scene so the
/// required copyright line remains visible even when the `EscMenu` Hub is open.
pub(super) fn tessellate_attribution_overlay(
    attribution: &str,
    surface_px: [u32; 2],
) -> Result<Vec<VectorVertex>, AppSimError> {
    let design = flight_chrome_design(None, surface_px);
    let mut buf = vec![0_u8; 32 * 1024];
    let mut w = SceneWriter::new(&mut buf)?;
    w.begin_layer(LayerId::Background)?;
    paint_attribution(&mut w, attribution, design[0])?;
    w.end_layer(LayerId::Background)?;
    let len = w.finish();
    tessellate(buf.get(..len).unwrap_or_default(), design, surface_px)
}

/// How far down a `surface_px` window the caption of `attribution` reaches, physical pixels:
/// what is laid out under it stays clear of it.
#[must_use]
pub fn attribution_bottom_px(attribution: &str, surface_px: [u32; 2]) -> f32 {
    let [design_w, design_h] = flight_chrome_design(None, surface_px);
    let lines = wrap_attribution_lines(attribution, design_w).len();
    if lines == 0 {
        return 0.0;
    }
    let [_, surface_h] = surface_px.map(|px| px.max(1) as f32);
    (4.0 + lines as f32 * 10.0) * surface_h / design_h
}

/// `google` and the credits of the `screens` of the flight deck as one text. Each has lines of
/// its own, so that a long one does not push the other out.
#[must_use]
pub fn joined_credits(google: Option<String>, screens: &[&str]) -> Option<String> {
    let screens = screens.join(", ");
    let texts = [google.unwrap_or_default(), screens];
    let texts: Vec<String> = texts.into_iter().filter(|text| !text.is_empty()).collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

/// The lines of `attribution`, at most three for each line of the text itself.
fn wrap_attribution_lines(attribution: &str, design_w: f32) -> Vec<String> {
    let max_chars = ((design_w - 20.0) / (7.5 * super::view::ADVANCE_PER_SIZE))
        .floor()
        .clamp(48.0, 220.0) as usize;
    let texts = attribution.lines();
    let lines = texts.flat_map(|text| {
        wrap_words(&glyph_safe(text, 512), max_chars)
            .into_iter()
            .take(3)
    });
    lines.collect()
}

fn paint_space_chrome(
    w: &mut SceneWriter<'_>,
    space: &SpaceHudChrome,
    design_w: f32,
) -> SceneResult {
    paint_space_fdai_widget(w, space)?;
    paint_space_orrery_widget(w, space, design_w)?;
    paint_space_bus_and_plume_widget(w, space)
}

fn paint_space_fdai_widget(w: &mut SceneWriter<'_>, space: &SpaceHudChrome) -> SceneResult {
    let (x, y, cw, ch) = (18.0, 522.0, 184.0, 180.0);
    w.fill_color(Palette::PANEL)?;
    w.stroke(Palette::EDGE, 1.5)?;
    w.rect(PaintMode::FillStroke, x, y, cw, ch)?;
    let left = Anchor {
        h: HAlign::Left,
        v: VAlign::Middle,
    };
    w.fill_color(Palette::TITLE)?;
    w.text(x + 10.0, y + 14.0, 9.5, left, "FDAI NAVBALL")?;
    w.fill_color(Palette::VALUE)?;
    w.text(x + cw - 52.0, y + 14.0, 9.0, left, space.frame_label)?;

    let (cx, cy, r) = (x + cw * 0.5, y + 100.0, 62.0);
    w.fill_color(Palette::STUDIO)?;
    w.stroke(Palette::EDGE, 1.5)?;
    w.circle(PaintMode::FillStroke, cx, cy, r)?;

    let up_b = space.fdai.q_ref_to_body * glam::DVec3::Z;
    let roll_angle = (up_b.x as f32).atan2(up_b.z as f32);
    let (hx, hy) = (roll_angle.cos() * (r - 4.0), roll_angle.sin() * (r - 4.0));
    w.stroke(Palette::HINT, 1.2)?;
    w.line(cx - hx, cy - hy, cx + hx, cy + hy)?;
    w.line(cx - 8.0, cy, cx + 8.0, cy)?;
    w.line(cx, cy - 8.0, cx, cy + 8.0)?;

    for (marker, label, ink) in [
        (space.fdai.prograde, "PRO", Palette::READOUT),
        (space.fdai.retrograde, "RET", Palette::WARN),
        (space.fdai.radial_out, "RAD", Palette::VALUE),
        (space.fdai.normal, "NRM", Palette::FOCUS),
        (space.fdai.maneuver_burn, "BRN", Palette::ATTENTION),
    ] {
        paint_fdai_marker(w, [cx, cy, r - 8.0], marker, label, ink)?;
    }
    Ok(())
}

fn paint_fdai_marker(
    w: &mut SceneWriter<'_>,
    [cx, cy, scale]: [f32; 3],
    marker: FdaiMarkerDir,
    label: &str,
    ink: Rgba8,
) -> SceneResult {
    let [dx, dy] = marker.disk_xy;
    let px = cx + dx.clamp(-0.92, 0.92) * scale;
    let py = cy - dy.clamp(-0.92, 0.92) * scale;
    w.fill_color(ink)?;
    w.stroke(ink, 1.4)?;
    let mode = if marker.front_hemisphere {
        PaintMode::FillStroke
    } else {
        PaintMode::Stroke
    };
    w.circle(mode, px, py, 4.2)?;
    w.fill_color(Palette::TITLE)?;
    w.text(px, py - 8.0, 7.5, centre(), label)
}

fn paint_space_orrery_widget(
    w: &mut SceneWriter<'_>,
    space: &SpaceHudChrome,
    design_w: f32,
) -> SceneResult {
    let (cw, ch) = (204.0, 180.0);
    let (x, y) = (design_w - cw - 18.0, 522.0);
    w.fill_color(Palette::PANEL)?;
    w.stroke(Palette::EDGE, 1.5)?;
    w.rect(PaintMode::FillStroke, x, y, cw, ch)?;
    let left = Anchor {
        h: HAlign::Left,
        v: VAlign::Middle,
    };
    w.fill_color(Palette::TITLE)?;
    w.text(x + 10.0, y + 14.0, 9.5, left, "3D ORRERY")?;
    if let Some(dsn) = space.dsn_link {
        let tag = if dsn.accessible {
            format!("DSN {:.1}S", dsn.light_time_s)
        } else {
            "DSN OCC".to_owned()
        };
        let safe = glyph_safe(&tag, 16);
        w.fill_color(if dsn.accessible {
            Palette::READOUT
        } else {
            Palette::WARN
        })?;
        w.text(x + cw - 82.0, y + 14.0, 8.5, left, &safe)?;
    }

    let (cx, cy, r) = (x + cw * 0.5, y + 100.0, 62.0);
    w.fill_color(Palette::STUDIO)?;
    w.stroke(Palette::EDGE, 1.2)?;
    w.circle(PaintMode::FillStroke, cx, cy, r)?;
    w.stroke(Palette::TRACK, 1.0)?;
    w.circle(PaintMode::Stroke, cx, cy, r * 0.5)?;

    for node in &space.orrery {
        let [nx_ndc, ny_ndc] = node.ndc_xy;
        let px = cx + nx_ndc.clamp(-0.86, 0.86) * (r - 6.0);
        let py = cy - ny_ndc.clamp(-0.86, 0.86) * (r - 6.0);
        let (label, ink, dot_r) = match node.id {
            10 => ("SUN", Palette::WARN, 4.5),
            399 => ("EAR", Palette::VALUE, 4.0),
            301 => ("MON", Palette::LABEL, 3.0),
            499 => ("MAR", Palette::ATTENTION, 3.5),
            1 => ("OWN", Palette::READOUT, 3.8),
            2 => ("L2", Palette::FOCUS, 3.5),
            _ => ("OBJ", Palette::HINT, 2.5),
        };
        w.fill_color(ink)?;
        w.stroke(ink, 1.2)?;
        w.circle(PaintMode::FillStroke, px, py, dot_r)?;
        w.fill_color(Palette::TITLE)?;
        w.text(px, py - 7.5, 7.5, centre(), label)?;
    }
    Ok(())
}

fn paint_space_bus_and_plume_widget(
    w: &mut SceneWriter<'_>,
    space: &SpaceHudChrome,
) -> SceneResult {
    let (x, y, cw, ch) = (18.0, 18.0, 268.0, 128.0);
    w.fill_color(Palette::PANEL)?;
    w.stroke(Palette::EDGE, 1.5)?;
    w.rect(PaintMode::FillStroke, x, y, cw, ch)?;
    let left = Anchor {
        h: HAlign::Left,
        v: VAlign::Middle,
    };
    w.fill_color(Palette::TITLE)?;
    w.text(x + 10.0, y + 14.0, 9.5, left, "BUS / RELATIVITY / PLUME")?;

    let bus = space.ownship_bus.or(space.jwst_bus);
    let (pwr_w, tau_us, rate_us_d) = bus.map_or((0.0, 0.0, 0.0), |b| {
        (
            b.solar_power_w,
            b.oscillator_tau_minus_tdb_s * 1.0e6,
            b.clock_rate_offset * 86_400.0 * 1.0e6,
        )
    });
    let line1 = glyph_safe(&format!("ARRAY {:5.0} W", pwr_w), 24);
    let line2 = glyph_safe(&format!("DTAU {:+7.2} US", tau_us), 24);
    let line3 = glyph_safe(&format!("RATE {:+6.1} US/D", rate_us_d), 24);
    w.fill_color(Palette::READOUT)?;
    w.text(x + 10.0, y + 38.0, 8.8, left, &line1)?;
    w.fill_color(Palette::VALUE)?;
    w.text(x + 10.0, y + 58.0, 8.8, left, &line2)?;
    w.fill_color(Palette::LABEL)?;
    w.text(x + 10.0, y + 78.0, 8.8, left, &line3)?;
    if space.epoch_clamped {
        w.fill_color(Palette::WARN)?;
        w.text(x + 10.0, y + 104.0, 8.2, left, "EPOCH CLAMPED TO DE440")?;
    } else {
        w.fill_color(Palette::HINT)?;
        w.text(x + 10.0, y + 104.0, 8.2, left, "DE440 EPHEMERIS NOMINAL")?;
    }

    paint_aerospike_plume_box(w, [x + 182.0, y + 28.0, 74.0, 88.0], space)
}

fn paint_aerospike_plume_box(
    w: &mut SceneWriter<'_>,
    [bx, by, bw, bh]: [f32; 4],
    space: &SpaceHudChrome,
) -> SceneResult {
    w.fill_color(Palette::STUDIO)?;
    w.stroke(Palette::EDGE, 1.0)?;
    w.rect(PaintMode::FillStroke, bx, by, bw, bh)?;
    let cx = bx + bw * 0.5;
    let nozzle_y = by + 18.0;
    w.fill_color(Palette::BUTTON)?;
    w.stroke(Palette::TITLE, 1.2)?;
    w.polygon(
        PaintMode::FillStroke,
        &[
            [cx - 10.0, by + 6.0],
            [cx + 10.0, by + 6.0],
            [cx + 15.0, nozzle_y],
            [cx - 15.0, nozzle_y],
        ],
    )?;
    let plume = space.plume;
    let len_px = if plume.visible {
        (plume.plume_length_m * 4.2).clamp(16.0, 56.0)
    } else {
        14.0
    };
    let half_w = (8.0 * plume.expansion_ratio.clamp(1.0, 3.5)).clamp(8.0, 28.0);
    let ink = if plume.visible {
        let [cr, cg, cb] = plume.core_emissive_rgb;
        Rgba8::rgba(
            (cr * 48.0).clamp(120.0, 255.0) as u8,
            (cg * 42.0).clamp(160.0, 255.0) as u8,
            (cb * 38.0).clamp(190.0, 255.0) as u8,
            220,
        )
    } else {
        Palette::TRACK
    };
    w.fill_color(ink)?;
    w.stroke(Palette::FOCUS, 1.2)?;
    w.polygon(
        PaintMode::FillStroke,
        &[
            [cx - 11.0, nozzle_y],
            [cx + 11.0, nozzle_y],
            [cx + half_w, nozzle_y + len_px],
            [cx, nozzle_y + len_px + 6.0],
            [cx - half_w, nozzle_y + len_px],
        ],
    )?;
    if plume.visible && plume.shock_diamond_spacing_m > 0.05 {
        w.fill_color(Palette::TITLE)?;
        w.circle(PaintMode::Fill, cx, nozzle_y + len_px * 0.45, 3.2)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::tessellate_flight_chrome;

    #[test]
    fn pacing_overlay_stays_below_attribution_and_inside_the_panel()
    -> Result<(), crate::error::AppSimError> {
        let mut report = super::Performance::default();
        report.size = [1440, 810];
        report.rates.display_hz = 120.0;
        report.rates.p95_ms = 17.0;
        report.rates.retained_pct = 100.0;
        report.rates.missed_pct = 100.0;
        let vertices =
            tessellate_flight_chrome(None, None, None, None, None, Some(report), [1280, 720])?;
        assert!(vertices.len() > 100);
        assert!(vertices.iter().all(|v| {
            let [x, y] = v.pos_px;
            (9.5..=352.5).contains(&x) && (17.5..=96.5).contains(&y)
        }));
        Ok(())
    }

    #[test]
    fn attribution_renders_top_left_without_box_and_omits_when_none()
    -> Result<(), crate::error::AppSimError> {
        let none_verts = tessellate_flight_chrome(None, None, None, None, None, None, [1280, 720])?;
        assert!(none_verts.is_empty());

        let verts = tessellate_flight_chrome(
            None,
            None,
            None,
            Some("Google, Vexcel"),
            None,
            None,
            [1280, 720],
        )?;
        assert!(!verts.is_empty());
        assert!(verts.iter().all(|v| {
            let [x, y] = v.pos_px;
            x < 400.0 && y < 24.0
        }));

        let long_attr = "Map data Google, Airbus, Maxar Technologies, CNES, Vexcel Imaging, USGS, NOAA, Sanborn, Bluesky";
        let wrapped = super::wrap_attribution_lines(long_attr, 360.0);
        assert!(wrapped.len() >= 2);
        let rejoined = wrapped.join(" ");
        assert!(rejoined.contains("VEXCEL"));
        assert!(rejoined.contains("BLUESKY"));
        Ok(())
    }
}
