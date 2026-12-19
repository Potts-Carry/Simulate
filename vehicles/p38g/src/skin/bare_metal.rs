//! Natural Alclad 24S-T bare-aluminum finish (`s/n 42-67060`, tactical `23`)
//! calibrated against WWII color photography (`Lockheed P-38J Lightning in
//! flight over California, circa 1944`, `42-68008`):
//! - Per-panel Alclad 24S-T reflectance, alloy-tint, and roughness variation
//!   with directional rolled mill grain across fuselage, booms, wings, canopy
//!   frames, and wing-root Karman fillets.
//! - Crisp flat Olive Drab 41 anti-glare strictly on the nose upper deck ahead
//!   of the windscreen and the inboard engine nacelle flanks facing the cockpit.
//! - Darker brushed stainless-steel heat-shield panel riveted around each GE
//!   B-13 turbosupercharger bay with subtle thermal discoloration and light
//!   exhaust/oil streaks.

use glam::Vec3;

use super::anchors::Anchors;
use super::markings::Marking;
use super::noise;
use super::seams::Relief;
use super::weathering::{self, Worn, smooth};
use super::{SkinPaint, SkinQuery};
use crate::stations::{BOOM_X, OLIVE_DRAB};

/// Base linear reflectance of factory rolled Alclad 24S-T clad aluminum.
const ALCLAD_BASE: Vec3 = Vec3::new(0.77, 0.79, 0.83);
/// Darker brushed stainless-steel heat-shield alloy around the turbocharger bay.
const STAINLESS_SHIELD: Vec3 = Vec3::new(0.45, 0.43, 0.41);
/// Straw-bronze thermal temper tint near hot exhaust hardware.
const HEAT_STRAW: Vec3 = Vec3::new(0.42, 0.35, 0.27);
/// Slate-blue high-temperature oxidation halo adjacent to the turbine bucket wheel.
const HEAT_BLUE: Vec3 = Vec3::new(0.30, 0.29, 0.35);

/// Evaluates the bare-metal Alclad 24S-T skin at `query`.
pub(crate) fn sample(
    anchors: &Anchors,
    markings: &[Marking],
    query: &SkinQuery<'_>,
    relief: Relief,
    footprint_in: f32,
) -> SkinPaint {
    let p = query.position;
    let n = query.normal;
    let panel = relief.sheet_tone - 0.5;
    let rolled = noise::fractal(Vec3::new(p.x * 26.0, p.y * 3.5, p.z * 26.0), 1.0) - 0.5;
    let fine = noise::fractal(p, 38.0) - 0.5;
    let alloy_tint = Vec3::new(1.0 - 0.024 * panel, 1.0, 1.0 + 0.024 * panel);
    let mut worn = Worn {
        albedo: ALCLAD_BASE * alloy_tint * (1.0 + panel * 0.16 + 0.045 * rolled + 0.02 * fine),
        roughness: (0.28 + panel * 0.09 + 0.045 * rolled + 0.02 * fine).clamp(0.21, 0.39),
        metallic: (0.81 - panel * 0.05).clamp(0.75, 0.87),
    };

    let shield_seam = apply_turbo_heat_shield(&mut worn, anchors, query.part, p, n);
    let glare = anti_glare_mask(anchors, query.part, p, n);
    if glare > 0.0 {
        let od = Vec3::from(OLIVE_DRAB.diffuse_rgb) * (0.94 + 0.08 * fine);
        worn.albedo = worn.albedo.lerp(od, glare);
        worn.roughness += (0.78 - worn.roughness) * glare;
        worn.metallic *= 1.0 - glare;
    }

    if query.part.starts_with("/P38g/Booms/")
        || query.part == "/P38g/Powerplant/TurboHousings"
        || query.part.contains("ChinOilCooler")
    {
        weathering::soot(&mut worn, anchors, p, n, 0.50, 2.2);
        weathering::oil(&mut worn, anchors, p, n, 0.28);
    }

    for marking in markings {
        if let Some(paint) = marking.paint(anchors, query.part, p, n, footprint_in) {
            worn.albedo = worn.albedo.lerp(paint.colour, paint.cover);
            worn.roughness += (0.46 - worn.roughness) * paint.cover;
            worn.metallic *= 1.0 - paint.cover;
        }
    }

    let seam = relief.seam.max(shield_seam);
    let dirt = 1.0 - 0.62 * seam - 0.20 * relief.rivet;
    SkinPaint {
        albedo: (worn.albedo * dirt).clamp(Vec3::ZERO, Vec3::ONE),
        roughness: (worn.roughness + 0.22 * seam - 0.05 * relief.rivet).clamp(0.16, 1.0),
        metallic: worn.metallic * (1.0 - seam),
        occlusion: 1.0 - 0.58 * seam - 0.18 * relief.rivet,
        normal: (n - relief.gradient).normalize_or(n),
    }
}

/// Darker brushed stainless-steel heat-shield panel riveted around the GE B-13
/// turbosupercharger bay, returning an extra seam/rivet factor at its border.
fn apply_turbo_heat_shield(
    worn: &mut Worn,
    anchors: &Anchors,
    part: &str,
    p: Vec3,
    n: Vec3,
) -> f32 {
    let on_housing = part == "/P38g/Powerplant/TurboHousings";
    let on_boom = part == "/P38g/Booms/UpperOlive";
    if !on_housing && !on_boom {
        return 0.0;
    }
    let fs = anchors.fs_in(p.y);
    let dx = (p.x.abs() - anchors.boom_x).abs();
    let (mask, border_seam) = if on_housing {
        (1.0_f32, 0.0_f32)
    } else {
        // Riveted stainless dorsal heat-shield apron FS 174..242 around the turbo bay.
        let along = smooth(173.5, 175.0, fs) * smooth(242.5, 241.0, fs);
        let across = smooth(0.355, 0.335, dx) * smooth(0.28, 0.42, n.z);
        let m = along * across;
        let edge_fs = (fs - 174.25).abs().min((fs - 241.75).abs());
        let edge_dx = (dx - 0.345).abs() / 0.0254;
        let border = if m > 0.05 && m < 0.995 {
            smooth(0.65, 0.0, edge_fs.min(edge_dx)) * 0.75
        } else {
            0.0
        };
        (m, border)
    };
    if mask <= 0.0 {
        return 0.0;
    }
    let brush = noise::fractal(Vec3::new(p.x * 48.0, p.y * 5.0, p.z * 48.0), 1.0) - 0.5;
    let mut steel = STAINLESS_SHIELD * (1.0 + 0.09 * brush);
    if let Some(&turbo) = anchors.turbo.iter().find(|t| t.x * p.x > 0.0) {
        let d = (p.x - turbo.x).hypot(p.y - turbo.y);
        let straw = smooth(0.50, 0.28, d) * smooth(0.20, 0.30, d);
        let blue = smooth(0.32, 0.22, d);
        steel = steel.lerp(HEAT_STRAW, straw * 0.55);
        steel = steel.lerp(HEAT_BLUE, blue * 0.65);
    }
    worn.albedo = worn.albedo.lerp(steel, mask);
    worn.roughness += ((0.37 + 0.06 * brush) - worn.roughness) * mask;
    worn.metallic += (0.85 - worn.metallic) * mask;
    border_seam
}

/// Crisp masked flat Olive Drab 41 anti-glare panel strictly on the nose upper
/// deck ahead of the windscreen and on the inboard engine nacelle flanks facing
/// the cockpit (matching WWII bare-metal P-38 photos such as `42-68008`).
fn anti_glare_mask(anchors: &Anchors, part: &str, p: Vec3, n: Vec3) -> f32 {
    let fs = anchors.fs_in(p.y);
    let nose_glare = if matches!(
        part,
        "/P38g/Gondola/NoseUpperDeck" | "/P38g/Gondola/UpperOlive"
    ) {
        // Taper the nose upper-deck anti-glare strip cleanly along the nose crown,
        // starting cleanly at the FS 17 nose-cap parting seam (leaving the rounded
        // nose cap tip and gondola side flanks gleaming bare Alclad).
        let deck_hw = 0.16 + 0.11 * smooth(17.0, 96.0, fs);
        smooth(deck_hw + 0.012, deck_hw - 0.012, p.x.abs())
            * smooth(16.4, 17.6, fs)
            * smooth(103.0, 99.5, fs)
            * smooth(0.22, 0.34, n.z)
    } else {
        0.0
    };
    let cowl_glare = if part == "/P38g/Booms/UpperOlive" {
        // Strictly the inboard nacelle cheek facing the cockpit (FS 74..158),
        // leaving the upper crown and outboard nacelle flank bare Alclad.
        smooth(73.0, 75.5, fs)
            * smooth(160.0, 156.5, fs)
            * smooth(BOOM_X - 0.01, BOOM_X - 0.05, p.x.abs())
            * smooth(-0.18, -0.32, p.x.signum() * n.x)
            * smooth(-0.18, -0.02, n.z)
    } else {
        0.0
    };
    nose_glare.max(cowl_glare)
}
