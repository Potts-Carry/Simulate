//! Operational NOAA Hurricane Hunter weathering for the Lockheed WP-3D Orion:
//! - Subtle per-panel aluminum skin sheet albedo & roughness modulation
//!   (eliminates flat CGI plastic sheen under midday, golden-hour, and overcast light)
//! - Authentic 4x Allison `T56-A-14` overwing jetpipe exhaust soot plumes
//!   trailing aft over trailing nacelles & upper wing/flap surfaces
//! - Hurricane salt-spray & rain streaking along lower fuselage belly seams,
//!   inspection hatches, and wing roots
//! - Subtle chin oil-cooler weeping on engine nacelles
//! - Differentiated operational patina between `N43RF` ("Miss Piggy", 1976) and
//!   senior airframe `N42RF` ("Kermit", 1975).

use glam::Vec3;

use super::Wp3dLivery;
use super::anchors::Anchors;
use super::noise::{self, smooth};

/// Matte carbon-brown/charcoal Allison T56-A-14 turbine exhaust soot.
const T56_SOOT_RGB: Vec3 = Vec3::new(0.025, 0.022, 0.020);
/// Warm salt-grime / hydraulic wash settling in belly seams & hatches.
const SALT_WASH_RGB: Vec3 = Vec3::new(0.18, 0.175, 0.165);
/// Dark amber-brown engine oil trace aft of nacelle chin oil-cooler scoops.
const NACELLE_OIL_RGB: Vec3 = Vec3::new(0.052, 0.042, 0.028);

/// Evaluated weathered PBR response before final seam/rivet micro-occlusion.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Worn {
    pub(crate) albedo: Vec3,
    pub(crate) roughness: f32,
    pub(crate) metallic: f32,
}

/// Local exposure & surface context for operational weathering.
pub(crate) struct Exposure<'a> {
    pub(crate) livery: Wp3dLivery,
    pub(crate) part: &'a str,
    pub(crate) position: Vec3,
    pub(crate) normal: Vec3,
    pub(crate) sky: f32,
    pub(crate) seam_in: f32,
    pub(crate) sheet_tone: f32,
    pub(crate) is_special_zone: bool,
}

/// Applies subtle sheet variation, 4x T56 exhaust soot, hurricane salt/rain
/// streaking, and nacelle oil weeping to `(albedo, roughness, metallic)`.
pub(crate) fn wear(
    anchors: &Anchors,
    at: &Exposure<'_>,
    albedo: Vec3,
    roughness: f32,
    metallic: f32,
) -> Worn {
    let mut worn = Worn {
        albedo,
        roughness,
        metallic,
    };
    let intensity = match at.livery {
        Wp3dLivery::N43rf => 1.00,
        Wp3dLivery::N42rf => 1.18,
    };
    panel_and_sheen(&mut worn, at, intensity);
    t56_exhaust_soot(&mut worn, anchors, at, intensity);
    hurricane_salt_streaks(&mut worn, anchors, at, intensity);
    if is_nacelle(at.part) {
        nacelle_oil_weeping(&mut worn, anchors, at, intensity);
    }
    worn.albedo = worn.albedo.clamp(Vec3::ZERO, Vec3::splat(0.95));
    worn.roughness = worn.roughness.clamp(0.14, 0.94);
    worn.metallic = worn.metallic.clamp(0.0, 1.0);
    worn
}

/// Subtle per-panel sheet reflectance & micro-grain roughness so painted
/// aluminum panels catch light realistically under every sky preset.
fn panel_and_sheen(worn: &mut Worn, at: &Exposure<'_>, intensity: f32) {
    let fine = noise::fractal(at.position, 12.0) - 0.5;
    let broad = noise::fractal(at.position, 1.4) - 0.5;
    let sheet = (at.sheet_tone - 0.5) * if at.is_special_zone { 0.025 } else { 0.052 };
    let seam_wash = smooth(1.10, 0.05, at.seam_in) * 0.11 * intensity;
    let hidden = (1.0 - at.sky).clamp(0.0, 1.0);
    let shade =
        (1.0 + sheet + 0.030 * fine + 0.022 * broad) * (1.0 - seam_wash) * (1.0 - 0.08 * hidden);
    worn.albedo *= shade;
    let r_delta = 0.045 * fine + 0.035 * (at.sheet_tone - 0.5) + 0.10 * seam_wash;
    worn.roughness += r_delta * if at.is_special_zone { 0.45 } else { 1.0 };
}

/// Authentic 4x Allison `T56-A-14` overwing jetpipe exhaust soot plumes trailing
/// aft across the trailing nacelles, upper wing trailing edge, and Fowler flaps.
fn t56_exhaust_soot(worn: &mut Worn, anchors: &Anchors, at: &Exposure<'_>, intensity: f32) {
    let eligible = at.part.contains("/Wing/")
        || at.part.contains("Flap")
        || at.part.contains("Aileron")
        || is_nacelle(at.part);
    if !eligible {
        return;
    }
    let p = at.position;
    let n = at.normal;
    let mut max_deposit = 0.0_f32;
    for exhaust in anchors.exhausts {
        // Soot begins around the overwing exhaust shroud (~1.4 m ahead of pipe exit)
        // and streams aft across the upper wing & flap trailing edge (~3.2 m reach).
        let shroud_start_y = exhaust.y + 1.35;
        let aft = shroud_start_y - p.y;
        if !(0.0..=4.6).contains(&aft) {
            continue;
        }
        let lateral = (p.x - exhaust.x).abs();
        let spread = 0.34 + 0.14 * aft;
        if lateral > spread * 1.15 {
            continue;
        }
        // Only deposit on upper / side-facing surfaces near or above exhaust elevation.
        let vert = (p.z - exhaust.z).abs();
        if vert > 0.95 {
            continue;
        }
        let streaks = 0.62 + 0.38 * noise::value(Vec3::new(p.x * 20.0, p.y * 0.75, p.z * 6.0));
        let core = (-((aft - 0.85).max(0.0)) / 2.65).exp()
            * smooth(0.0, 0.30, aft)
            * smooth(spread, spread * 0.25, lateral)
            * smooth(0.95, 0.25, vert)
            * smooth(-0.20, 0.35, n.z + 0.15)
            * streaks;
        max_deposit = max_deposit.max(core);
    }
    let d = (max_deposit * 0.82 * intensity).clamp(0.0, 0.88);
    if d > 0.005 {
        worn.albedo = worn.albedo.lerp(T56_SOOT_RGB, d);
        worn.roughness += (0.86 - worn.roughness) * d;
        worn.metallic *= 1.0 - 0.88 * d;
    }
}

/// Subtle hurricane salt-spray & rain streaking along lower fuselage belly seams,
/// aft of the LF radome collar, and around wing-root inspection hatches.
fn hurricane_salt_streaks(worn: &mut Worn, anchors: &Anchors, at: &Exposure<'_>, intensity: f32) {
    let p = at.position;
    let n = at.normal;
    let wl = anchors.wl_in(p.z);
    // Belly & lower-flank rain/salt runback below cheatline (WL < 134).
    let belly_zone = smooth(136.0, 110.0, wl) * smooth(0.30, -0.35, n.z);
    if belly_zone <= 0.01 {
        return;
    }
    let streak = noise::value(Vec3::new(p.x * 16.0, p.y * 0.55, p.z * 14.0));
    let seam_run = smooth(1.80, 0.10, at.seam_in);
    let deposit = belly_zone * smooth(0.46, 0.86, streak) * (0.14 + 0.24 * seam_run) * intensity;
    let d = deposit.clamp(0.0, 0.34);
    if d > 0.005 {
        worn.albedo = worn.albedo.lerp(SALT_WASH_RGB, d);
        worn.roughness += (0.58 - worn.roughness) * d * 0.65;
    }
}

/// Faint amber-brown oil streaks aft of the 4 Allison T56 chin oil-cooler scoops.
fn nacelle_oil_weeping(worn: &mut Worn, anchors: &Anchors, at: &Exposure<'_>, intensity: f32) {
    let p = at.position;
    let n = at.normal;
    if n.z > 0.10 {
        return;
    }
    let mut best = 0.0_f32;
    for nac in anchors.nacelles {
        let lateral = (p.x - nac.x).abs();
        let aft = nac.y - p.y;
        if lateral > 0.60 || !(0.30..=5.5).contains(&aft) {
            continue;
        }
        let lines = noise::value(Vec3::new(p.x * 26.0, p.y * 0.45, p.z * 8.0));
        let trace = smooth(0.60, 0.18, lateral)
            * smooth(0.30, 0.90, aft)
            * smooth(5.5, 2.2, aft)
            * smooth(0.50, 0.85, lines)
            * (-n.z).clamp(0.0, 1.0);
        best = best.max(trace);
    }
    let d = (best * 0.42 * intensity).clamp(0.0, 0.48);
    if d > 0.005 {
        worn.albedo = worn.albedo.lerp(NACELLE_OIL_RGB, d);
        worn.roughness += (0.30 - worn.roughness) * d * 0.5;
        worn.metallic *= 1.0 - 0.65 * d;
    }
}

fn is_nacelle(path: &str) -> bool {
    path.contains("/Nacelles/") || path.contains("/Powerplant/") || path.contains("Nacelle")
}
