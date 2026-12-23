//! Classic NOAA exterior markings, typography, flags, emblems, and safety
//! stencils placed in exact Lockheed `(FS, BL, WL)` drawing stations.
//!
//! Reading-direction invariants (verified against `user_01` and `user_02`):
//! - `"UNITED STATES DEPT. OF COMMERCE"`, `"NOAA"`, `"N43RF"`, and `"N42RF"`
//!   ALWAYS read left-to-right on BOTH port (`-X`) and starboard (`+X`) sides.
//! - All 50-star US Flags ALWAYS place the blue union canton FORWARD (toward
//!   the aircraft nose) on BOTH port and starboard sides.

mod catalog;

use glam::{Vec2, Vec3};

use super::anchors::Anchors;
use super::emblems::{self, InkPaint};
use super::glyphs::Lettering;
use super::noise::smooth;
use super::scheme::INSIGNIA_RED_RGB;
use super::{MarkingKind, MarkingSite, Wp3dLivery};

/// Pre-built zero-allocation-per-texel marking catalog for one [`Wp3dLivery`].
#[derive(Clone, Debug)]
pub(crate) struct MarkingCatalog {
    items: Vec<Placed>,
}

impl MarkingCatalog {
    /// Builds the complete marking catalog for `livery`.
    pub(crate) fn new(livery: Wp3dLivery) -> Self {
        Self {
            items: catalog::build(livery),
        }
    }

    /// Returns all primary [`MarkingSite`] records in painting order.
    pub(crate) fn sites(&self, anchors: &Anchors) -> Vec<MarkingSite> {
        let mut out = Vec::with_capacity(12);
        for placed in &self.items {
            let Some(kind) = placed.kind else {
                continue;
            };
            let bl = match placed.surface {
                Surface::Fuselage => placed.side * 68.0,
                Surface::Fin => placed.side * 8.0,
                Surface::WingUpper => placed.side * placed.wl_in,
            };
            let on_axis = match placed.surface {
                Surface::WingUpper => anchors.station_m(placed.fs_in, bl, 130.0),
                Surface::Fuselage | Surface::Fin => {
                    anchors.station_m(placed.fs_in, bl, placed.wl_in)
                }
            };
            let facing = match placed.surface {
                Surface::WingUpper => Vec3::Z,
                Surface::Fuselage | Surface::Fin => Vec3::new(placed.side, 0.0, 0.0),
            };
            out.push(MarkingSite {
                kind,
                on_axis,
                facing,
            });
        }
        out
    }

    /// Evaluates and composites all markings onto `albedo` at `(p, n)` with zero allocations.
    pub(crate) fn apply_all(
        &self,
        anchors: &Anchors,
        path: &str,
        p: Vec3,
        n: Vec3,
        footprint_in: f32,
        albedo: &mut Vec3,
    ) {
        let Some(surface) = classify_surface(path, n) else {
            return;
        };
        let fs = anchors.fs_in(p.y);
        let bl = anchors.bl_in(p.x);
        let wl = anchors.wl_in(p.z);
        let aa = footprint_in.max(0.04);

        for placed in &self.items {
            if placed.surface != surface {
                continue;
            }
            if let Some(ink) = evaluate_placed(placed, fs, bl, wl, n, aa) {
                *albedo = albedo.lerp(ink.colour, ink.cover);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Surface {
    Fuselage,
    Fin,
    WingUpper,
}

#[derive(Clone, Copy, Debug)]
struct Placed {
    kind: Option<MarkingKind>,
    surface: Surface,
    side: f32,
    fs_in: f32,
    wl_in: f32,
    angle_rad: f32,
    art: Art,
}

#[derive(Clone, Copy, Debug)]
enum Art {
    Text {
        text: &'static str,
        height_in: f32,
        lettering: Lettering,
        stroke: f32,
        colour: Vec3,
    },
    UsFlag {
        width_in: f32,
        height_in: f32,
    },
    NoaaEmblem {
        diameter_in: f32,
    },
    CharacterBadge {
        diameter_in: f32,
        livery: Wp3dLivery,
    },
    MissionGrid {
        width_in: f32,
        height_in: f32,
        livery: Wp3dLivery,
    },
    RescueArrow {
        length_in: f32,
        width_in: f32,
    },
    CutBox {
        width_in: f32,
        height_in: f32,
    },
    Outline {
        width_in: f32,
        height_in: f32,
        stroke_in: f32,
        colour: Vec3,
    },
    PropStripe {
        height_in: f32,
    },
    Plate {
        width_in: f32,
        height_in: f32,
        colour: Vec3,
    },
}

fn classify_surface(path: &str, n: Vec3) -> Option<Surface> {
    if path.contains("Vtail")
        || path.contains("VTail")
        || path.contains("Vertical")
        || path.contains("Fin")
        || path.contains("Rudder")
    {
        return Some(Surface::Fin);
    }
    if path.contains("/Wing/") || path.contains("Flap") || path.contains("Aileron") {
        return (n.z > 0.45).then_some(Surface::WingUpper);
    }
    if path.contains("/Fuselage/") || path.contains("Door") {
        return Some(Surface::Fuselage);
    }
    None
}

fn evaluate_placed(
    placed: &Placed,
    fs: f32,
    bl: f32,
    wl: f32,
    n: Vec3,
    aa: f32,
) -> Option<InkPaint> {
    if placed.surface == Surface::WingUpper {
        return evaluate_wing_stencil(placed, fs, bl, aa);
    }
    if bl * placed.side < -1.0 || n.x * placed.side < 0.25 {
        return None;
    }
    // Port (`side < 0`): nose (+Y, smaller FS) is LEFT -> reading left-to-right increases FS (`fs - center`).
    // Starboard (`side > 0`): tail (larger FS) is LEFT -> reading left-to-right decreases FS (`center - fs`).
    let rx = if placed.side < 0.0 {
        fs - placed.fs_in
    } else {
        placed.fs_in - fs
    };
    // On the cylindrical fuselage barrel (R = 68 in centred at WL 150), use true
    // surface arc-length so titles & flags never stretch vertically on the upper shoulder.
    let ry = if placed.surface == Surface::Fuselage {
        fuselage_arc_in(wl) - fuselage_arc_in(placed.wl_in)
    } else {
        wl - placed.wl_in
    };
    let (half_w, half_h) = art_half_bounds(placed.art);
    let pad = half_w.max(half_h) + aa + 1.5;
    if rx.abs() > pad || ry.abs() > pad {
        return None;
    }
    let at = if placed.angle_rad.abs() > 1e-5 {
        let (s, c) = (-placed.angle_rad).sin_cos();
        Vec2::new(rx * c - ry * s, rx * s + ry * c)
    } else {
        Vec2::new(rx, ry)
    };
    let union_on_left = placed.side < 0.0;
    let upside_down = placed.angle_rad.cos() < -0.05;
    paint_art(placed.art, at, union_on_left, upside_down, aa)
}

fn evaluate_wing_stencil(placed: &Placed, fs: f32, bl: f32, aa: f32) -> Option<InkPaint> {
    let target_bl = placed.side * placed.wl_in;
    let dx = bl - target_bl;
    let dy = placed.fs_in - fs;
    let (hw, hh) = art_half_bounds(placed.art);
    if dx.abs() > hw + aa + 1.0 || dy.abs() > hh + aa + 1.0 {
        return None;
    }
    paint_art(placed.art, Vec2::new(dx, dy), true, false, aa)
}

/// Converts fuselage waterline (inches) to cylindrical skin arc-length around the
/// `R68"` constant barrel centreline (`WL 150`), preventing vertical stretch on
/// upper-shoulder titles and flags.
fn fuselage_arc_in(wl: f32) -> f32 {
    const RADIUS_IN: f32 = 68.0;
    const CENTER_WL_IN: f32 = 150.0;
    let s = ((wl - CENTER_WL_IN) / RADIUS_IN).clamp(-0.98, 0.98);
    CENTER_WL_IN + RADIUS_IN * s.asin()
}

fn art_half_bounds(art: Art) -> (f32, f32) {
    match art {
        Art::Text {
            text,
            height_in,
            lettering,
            ..
        } => (lettering.width(text) * height_in * 0.55, height_in * 0.65),
        Art::UsFlag {
            width_in,
            height_in,
        }
        | Art::MissionGrid {
            width_in,
            height_in,
            ..
        }
        | Art::CutBox {
            width_in,
            height_in,
        }
        | Art::Outline {
            width_in,
            height_in,
            ..
        } => (width_in * 0.55, height_in * 0.55),
        Art::NoaaEmblem { diameter_in } | Art::CharacterBadge { diameter_in, .. } => {
            (diameter_in * 0.55, diameter_in * 0.55)
        }
        Art::RescueArrow {
            length_in,
            width_in,
        } => (length_in * 0.60, width_in * 0.90),
        Art::PropStripe { height_in } => (4.0, height_in * 0.55),
        Art::Plate {
            width_in,
            height_in,
            ..
        } => (width_in * 0.55, height_in * 0.55),
    }
}

fn paint_art(
    art: Art,
    at: Vec2,
    union_on_left: bool,
    placed_upside_down: bool,
    aa: f32,
) -> Option<InkPaint> {
    match art {
        Art::Text {
            text,
            height_in,
            lettering,
            stroke,
            colour,
        } => {
            let h = height_in.max(0.1);
            let local = Vec2::new(at.x / h + lettering.width(text) * 0.5, at.y / h + 0.5);
            let d = lettering.outline_distance(text, local, 0.5 * stroke) * h;
            let cover = 1.0 - smooth(-0.5 * aa, 0.5 * aa, d);
            (cover > 0.0).then_some(InkPaint { colour, cover })
        }
        Art::UsFlag {
            width_in,
            height_in,
        } => emblems::us_flag(at, width_in, height_in, union_on_left, aa),
        Art::NoaaEmblem { diameter_in } => emblems::noaa_meatball(at, diameter_in, aa),
        Art::CharacterBadge {
            diameter_in,
            livery,
        } => emblems::character_badge(at, diameter_in, livery, aa),
        Art::MissionGrid {
            width_in,
            height_in,
            livery,
        } => emblems::mission_grid(at, width_in, height_in, livery, aa),
        Art::RescueArrow {
            length_in,
            width_in,
        } => emblems::rescue_arrow(at, length_in, width_in, placed_upside_down, aa),
        Art::CutBox {
            width_in,
            height_in,
        } => emblems::dashed_cut_box(at, Vec2::new(width_in, height_in), aa),
        Art::Outline {
            width_in,
            height_in,
            stroke_in,
            colour,
        } => emblems::perimeter_outline(at, Vec2::new(width_in, height_in), stroke_in, colour, aa),
        Art::PropStripe { height_in } => {
            let d = emblems::box_sdf(at, Vec2::new(1.1, height_in * 0.5));
            let cover = 1.0 - smooth(-0.5 * aa, 0.5 * aa, d);
            (cover > 0.0).then_some(InkPaint {
                colour: INSIGNIA_RED_RGB,
                cover,
            })
        }
        Art::Plate {
            width_in,
            height_in,
            colour,
        } => {
            let d = emblems::box_sdf(at, Vec2::new(width_in, height_in) * 0.5 - 1.0) - 1.0;
            let cover = 1.0 - smooth(-0.5 * aa, 0.5 * aa, d);
            (cover > 0.0).then_some(InkPaint { colour, cover })
        }
    }
}
