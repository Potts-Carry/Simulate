//! The factory USAAF camouflage finish: Olive Drab No. 41 (ANA 613) over
//! Neutral Gray No. 43 (ANA 603) per Spec 24114, applied with a smooth
//! airbrushed feather-edge demarcation along the central gondola, engine
//! cowlings, tail booms, and radiator scoops.
//!
//! Demarcation heights are calibrated against period and restored P-38
//! side/quarter photographs (`p38_02_339fs-43-2239-fighter2-lfq.jpg`,
//! `p38_08_p38f-41-7631-goxhill-rside.jpg`, `p38_05_p38h5-42-67079-rfq-above.jpg`,
//! and Wikimedia Commons `41-7630` Glacier Girl colour profiles) so the
//! paint transition follows a continuous sprayed contour independent of the
//! mesh's `UpperOlive` / `LowerGray` seam.

use glam::Vec3;

use super::P38Livery;
use super::anchors::Anchors;
use super::noise;
use super::weathering::smooth;
use crate::mesh::P38Material;
use crate::stations::{NEUTRAL_GRAY, OLIVE_DRAB};

/// Semi-matte Olive Drab roughness before Guadalcanal field wear: catches broad
/// sunlit sheen on upper wings/booms (42-12842 and 42-67079 photo matches).
const FIELD_OLIVE_ROUGHNESS: f32 = 0.54;
/// Restored warbird satin Olive Drab roughness (`41-7630` Glacier Girl,
/// Sun 'n Fun / Chino colour photography).
const RESTORED_OLIVE_ROUGHNESS: f32 = 0.42;
/// Restored warbird satin Neutral Gray roughness.
const RESTORED_GRAY_ROUGHNESS: f32 = 0.46;

/// Half-width of the sprayed feather-edge transition band, inches.
const FEATHER_HALF_IN: f32 = 1.45;

fn rgb(material: P38Material) -> Vec3 {
    Vec3::from(material.diffuse_rgb)
}

/// Linear base colour and perceptual roughness for `livery` at Neutral Gray
/// share `gray_blend` (`0.0` = Olive Drab 41, `1.0` = Neutral Gray 43).
pub(crate) fn base(livery: P38Livery, gray_blend: f32) -> (Vec3, f32) {
    let (olive_rgb, olive_r, gray_rgb, gray_r) = match livery {
        P38Livery::GlacierGirl => (
            rgb(OLIVE_DRAB) * Vec3::new(0.96, 1.02, 0.90),
            RESTORED_OLIVE_ROUGHNESS,
            rgb(NEUTRAL_GRAY) * Vec3::new(0.98, 0.99, 1.01),
            RESTORED_GRAY_ROUGHNESS,
        ),
        P38Livery::MissVirginia | P38Livery::BareMetal => (
            rgb(OLIVE_DRAB),
            FIELD_OLIVE_ROUGHNESS,
            rgb(NEUTRAL_GRAY),
            NEUTRAL_GRAY.roughness,
        ),
    };
    let t = gray_blend.clamp(0.0, 1.0);
    (
        olive_rgb.lerp(gray_rgb, t),
        olive_r + (gray_r - olive_r) * t,
    )
}

/// Smooth Neutral Gray 43 share (`0.0` = OD 41, `1.0` = Neutral Gray 43) at
/// world point `p` with outward normal `normal` on `path`.
pub(crate) fn gray_blend(anchors: &Anchors, path: &str, p: Vec3, normal: Vec3) -> f32 {
    if is_always_olive(path) {
        return 0.0;
    }
    if is_always_gray(path) {
        return 1.0;
    }
    let fs = anchors.fs_in(p.y);
    let wl = anchors.wl_in(p.z);
    let spray_wave = (noise::fractal(p, 1.8) - 0.5) * 0.95;
    let spray_mist = (noise::fractal(p, 28.0) - 0.5) * 0.45;
    let wl_noisy = wl + spray_wave + spray_mist;
    if path.starts_with("/P38g/Gondola/") {
        let demarc = gondola_demarc_wl(fs);
        return smooth(demarc + FEATHER_HALF_IN, demarc - FEATHER_HALF_IN, wl_noisy);
    }
    if path.starts_with("/P38g/Booms/")
        || path.starts_with("/P38g/Powerplant/RadiatorScoops")
        || path.starts_with("/P38g/Powerplant/ChinOilCooler")
        || path.starts_with("/P38g/Cooling/")
    {
        let demarc = boom_demarc_wl(fs);
        let side_blend = smooth(demarc + FEATHER_HALF_IN, demarc - FEATHER_HALF_IN, wl_noisy);
        // Smoothly fade the tail-boom underside gray out ahead of the vertical fin root.
        let tail_fade = smooth(404.0, 386.0, fs);
        return (side_blend * tail_fade).clamp(0.0, 1.0);
    }
    // Tailplane lower root fillets blend smoothly from Neutral Gray under the stabiliser
    // into Olive Drab as the fillet curves onto the vertical fin wall.
    if path == "/P38g/Empennage/TailFilletsUnderside" {
        return smooth(0.18, -0.35, normal.z + spray_mist * 0.08).clamp(0.0, 1.0);
    }
    // Wing, flaps, ailerons, horizontal tail, elevator: soft leading-edge wrap.
    if path.ends_with("LowerGray") || path.ends_with("Underside") {
        let wrap = smooth(0.32, -0.08, normal.z + spray_mist * 0.10);
        return wrap.clamp(0.0, 1.0);
    }
    smooth(0.08, -0.28, normal.z + spray_mist * 0.10)
}

fn is_always_olive(path: &str) -> bool {
    path.contains("VerticalFins")
        || path.contains("Rudder")
        || path.contains("/Spinner")
        || path.starts_with("/P38g/Canopy/")
        || path == "/P38g/Powerplant/TurboHousings"
        || path == "/P38g/Powerplant/IntercoolerLouvers"
        || path == "/P38g/Gondola/AerialMasts"
        || path == "/P38g/Wing/KarmanFillets"
        || path == "/P38g/Wing/CoveSeals"
        || path == "/P38g/Empennage/TailFillets"
}

fn is_always_gray(path: &str) -> bool {
    path.contains("/GearDoor")
        || path == "/P38g/Gondola/ShellChuteLips"
        || path == "/P38g/Wing/InnerPylons"
        || path == "/P38g/Wing/FowlerCanoes"
        || path == "/P38g/Powerplant/IntercoolerVanes"
        || path == "/P38g/Powerplant/IntercoolerExitFlaps"
        || path.starts_with("/P38g/Cooling/OilShutter")
}

/// Piecewise-linear Spec 24114 waterline height (inches above FRL) along the
/// central gondola (`FS 0..236`). Sits cleanly below nose markings (`WL 5` for
/// `"147"`, `WL -1.5` for `"5757"`) and sweeps smoothly to the wing root.
fn gondola_demarc_wl(fs: f32) -> f32 {
    const KNOTS: &[(f32, f32)] = &[
        (0.0, -6.4),
        (16.0, -6.8),
        (48.0, -5.4),
        (88.0, -5.2),
        (132.0, -7.8),
        (185.0, -6.0),
        (236.0, -1.0),
    ];
    interp_knots(KNOTS, fs)
}

/// Piecewise-linear Spec 24114 waterline height (inches above FRL) along the
/// twin engine cowlings, booms, and radiator scoops (`FS 71..404`). Follows
/// `41-7630` and `41-7631` profiles: wrapping low down the forward cowl above
/// the chin scoop, passing below the boom star, rising gently across the lower
/// third of the radiator scoop, and tapering along the aft boom belly.
fn boom_demarc_wl(fs: f32) -> f32 {
    const KNOTS: &[(f32, f32)] = &[
        (70.0, -8.5),
        (98.0, -10.2),
        (135.0, -9.2),
        (185.0, -7.4),
        (225.0, -5.2),
        (264.0, 4.2),
        (298.0, 6.4),
        (316.0, 7.2),
        (355.0, 11.8),
        (398.0, 16.5),
    ];
    interp_knots(KNOTS, fs)
}

fn interp_knots(knots: &[(f32, f32)], x: f32) -> f32 {
    let Some(&first) = knots.first() else {
        return 0.0;
    };
    if x <= first.0 {
        return first.1;
    }
    for pair in knots.windows(2) {
        if let &[(x0, y0), (x1, y1)] = pair
            && x <= x1
        {
            let t = ((x - x0) / (x1 - x0).max(1e-4)).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            return y0 + (y1 - y0) * s;
        }
    }
    knots.last().map_or(first.1, |&(_, y)| y)
}
