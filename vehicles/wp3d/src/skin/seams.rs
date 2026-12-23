//! Panel seams, double-row Lockheed flush rivets, nacelle Dzus cowling
//! fasteners, tangent-space normal bevel/dimple perturbations, and per-panel
//! aluminum sheet tone variation for `Wp3dSkin`.

use glam::{Vec2, Vec3};

use super::anchors::{Anchors, M_PER_IN};
use super::noise::{self, smooth};
use super::panel_lines;
use super::panels::{Hit, LineSet};
use crate::stations::NACELLE_SPECS;

/// Width & depth of a flush skin seam gap, inches (calibrated for a 110 ft Orion 4K atlas).
const SEAM_WIDTH_IN: f32 = 0.085;
const SEAM_DEPTH_IN: f32 = 0.022;
/// Width of the shut line around a door or hatch, and its corner radius, inches.
const DOOR_GAP_IN: f32 = 0.30;
const DOOR_CORNER_IN: f32 = 4.0;
/// Standard Lockheed flush rivet row offset, pitch, and head radius, inches.
const RIVET_OFFSET_IN: f32 = 0.45;
const RIVET_PITCH_IN: f32 = 1.20;
const RIVET_RADIUS_IN: f32 = 0.105;
/// Nacelle QEC Dzus fastener offset, pitch, and head radius, inches.
const DZUS_OFFSET_IN: f32 = 0.55;
const DZUS_PITCH_IN: f32 = 1.80;
const DZUS_RADIUS_IN: f32 = 0.135;
/// Grid cells searched when raycasting closed panel boundaries.
const PANEL_REACH_CELLS: i32 = 10;

/// Evaluated panel seam, flush rivet / Dzus relief, and per-panel sheet tone.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Relief {
    /// Share of the texel covered by a dark recessed seam gap (`0..1`).
    pub(crate) seam: f32,
    /// Share of the texel covered by the open shut line around a door or hatch (`0..1`).
    pub(crate) gap: f32,
    /// Share of the texel covered by a flush rivet or Dzus fastener (`0..1`).
    pub(crate) rivet: f32,
    /// Height gradient in the surface tangent plane (aircraft frame), subtracted
    /// from the geometric normal for crisp bevel/dimple lighting.
    pub(crate) gradient: Vec3,
    /// Distance to nearest panel seam in inches (grime & salt streaking follow seams).
    pub(crate) distance_in: f32,
    /// Deterministic per-panel sheet reflectance tone in `[0, 1]`.
    pub(crate) sheet_tone: f32,
}

impl Relief {
    const NONE: Self = Self {
        seam: 0.0,
        gap: 0.0,
        rivet: 0.0,
        gradient: Vec3::ZERO,
        distance_in: f32::INFINITY,
        sheet_tone: 0.5,
    };
}

/// Pre-indexed Lockheed WP-3D panel break tables ready for O(1) texel queries.
#[derive(Clone, Debug)]
pub(crate) struct Seams {
    fuselage_side: LineSet,
    fuselage_top: LineSet,
    wing_half: LineSet,
    htail_half: LineSet,
    vtail_side: LineSet,
    nacelle_local: LineSet,
}

impl Seams {
    /// Builds all spatial-hashed WP-3D panel tables projected into physical inches.
    pub(crate) fn new(anchors: &Anchors) -> Self {
        let cell = Vec2::splat(10.0);
        let wing_half = LineSet::projected(panel_lines::WING_HALF, cell, |[bl, frac]| {
            let (le_y, te_y) = anchors.wing_chord(bl * M_PER_IN);
            let y = le_y + frac * (te_y - le_y);
            Some(Vec2::new(bl, anchors.fs_in(y)))
        });
        let htail_half = LineSet::projected(panel_lines::HTAIL_HALF, cell, |[bl, frac]| {
            let (le_y, te_y) = anchors.htail_chord(bl * M_PER_IN);
            let y = le_y + frac * (te_y - le_y);
            Some(Vec2::new(bl, anchors.fs_in(y)))
        });
        let vtail_side = LineSet::projected(panel_lines::VTAIL_SIDE, cell, |[wl, frac]| {
            let (le_y, te_y) = anchors.vtail_chord(anchors.wl_m(wl));
            let y = le_y + frac * (te_y - le_y);
            Some(Vec2::new(anchors.fs_in(y), wl))
        });
        Self {
            fuselage_side: LineSet::new(panel_lines::FUSELAGE_SIDE, cell),
            fuselage_top: LineSet::new(panel_lines::FUSELAGE_TOP, cell),
            wing_half,
            htail_half,
            vtail_side,
            nacelle_local: LineSet::new(panel_lines::NACELLE_LOCAL, Vec2::splat(8.0)),
        }
    }

    /// Evaluates seam gap, flush rivet / Dzus dimple gradient, and per-panel sheet tone.
    pub(crate) fn relief(
        &self,
        anchors: &Anchors,
        path: &str,
        p: Vec3,
        n: Vec3,
        footprint_in: f32,
    ) -> Relief {
        let Some(loc) = self.locate(anchors, path, p, n) else {
            return Relief {
                sheet_tone: grid_sheet_tone(p),
                ..Relief::NONE
            };
        };
        let mut relief = loc.set.nearest(loc.at).map_or(Relief::NONE, |hit| {
            shape(hit, loc.u_axis, loc.v_axis, n, footprint_in, loc.is_dzus)
        });
        relief.sheet_tone = panel_sheet_tone(&loc, p);
        if std::ptr::eq(loc.set, &self.fuselage_side) {
            let side = if p.x < 0.0 { -1 } else { 1 };
            relief.gap = door_gap(loc.at, side, footprint_in);
        }
        relief
    }

    fn locate(&self, anchors: &Anchors, path: &str, p: Vec3, n: Vec3) -> Option<Located<'_>> {
        let fs = anchors.fs_in(p.y);
        let bl = anchors.bl_in(p.x);
        let wl = anchors.wl_in(p.z);
        let side = if p.x < 0.0 { -1 } else { 1 };

        if path.contains("/Nacelles/") || path.contains("/Powerplant/") || path.contains("Nacelle")
        {
            let spec = nearest_nacelle(bl);
            let top = n.z.abs() > n.x.abs();
            let local_v = if top {
                bl - spec.bl_in
            } else {
                wl - spec.thrust_wl_in
            };
            return Some(Located {
                set: &self.nacelle_local,
                at: Vec2::new(fs, local_v),
                u_axis: Vec3::NEG_Y,
                v_axis: if top { Vec3::X } else { Vec3::Z },
                salt: [5, spec.engine_index as i32],
                is_dzus: true,
            });
        }
        if path.contains("/Wing/") || path.contains("Flap") || path.contains("Aileron") {
            return Some(Located {
                set: &self.wing_half,
                at: Vec2::new(bl.abs(), fs),
                u_axis: if p.x < 0.0 { Vec3::NEG_X } else { Vec3::X },
                v_axis: Vec3::NEG_Y,
                salt: [1, side],
                is_dzus: false,
            });
        }
        self.locate_empennage_or_hull(path, fs, bl, wl, n, side)
    }

    fn locate_empennage_or_hull(
        &self,
        path: &str,
        fs: f32,
        bl: f32,
        wl: f32,
        n: Vec3,
        side: i32,
    ) -> Option<Located<'_>> {
        if path.contains("Htail") || path.contains("Horizontal") || path.contains("Elevator") {
            return Some(Located {
                set: &self.htail_half,
                at: Vec2::new(bl.abs(), fs),
                u_axis: if side < 0 { Vec3::NEG_X } else { Vec3::X },
                v_axis: Vec3::NEG_Y,
                salt: [2, side],
                is_dzus: false,
            });
        }
        if path.contains("Vtail")
            || path.contains("Vertical")
            || path.contains("Fin")
            || path.contains("Rudder")
        {
            return Some(Located {
                set: &self.vtail_side,
                at: Vec2::new(fs, wl),
                u_axis: Vec3::NEG_Y,
                v_axis: Vec3::Z,
                salt: [3, side],
                is_dzus: false,
            });
        }
        if path.contains("/Fuselage/") || path.contains("Door") || path.contains("Tdr") {
            if n.z.abs() > n.x.abs() * 1.15 {
                return Some(Located {
                    set: &self.fuselage_top,
                    at: Vec2::new(fs, bl),
                    u_axis: Vec3::NEG_Y,
                    v_axis: Vec3::X,
                    salt: [4, if n.z >= 0.0 { 1 } else { -1 }],
                    is_dzus: false,
                });
            }
            return Some(Located {
                set: &self.fuselage_side,
                at: Vec2::new(fs, wl),
                u_axis: Vec3::NEG_Y,
                v_axis: Vec3::Z,
                salt: [4, side * 2],
                is_dzus: false,
            });
        }
        None
    }
}

/// Share of the texel covered by the shut line of a door or hatch on this side.
fn door_gap(at: Vec2, side: i32, footprint_in: f32) -> f32 {
    let distance = panel_lines::DOOR_GAPS
        .iter()
        .filter(|door| door.side == side)
        .map(|door| {
            let ([fs0, fs1], [wl0, wl1]) = (door.fs_in, door.wl_in);
            let (low, high) = (Vec2::new(fs0, wl0), Vec2::new(fs1, wl1));
            let half = (high - low) * 0.5 - Vec2::splat(DOOR_CORNER_IN);
            let out = (at - (low + high) * 0.5).abs() - half;
            (out.max(Vec2::ZERO).length() + out.max_element().min(0.0) - DOOR_CORNER_IN).abs()
        })
        .fold(f32::INFINITY, f32::min);
    let width = DOOR_GAP_IN.max(footprint_in);
    let line = 1.0
        - smooth(
            0.5 * width - 0.5 * footprint_in,
            0.5 * width + 0.5 * footprint_in,
            distance,
        );
    line * (DOOR_GAP_IN / width)
}

struct Located<'a> {
    set: &'a LineSet,
    at: Vec2,
    u_axis: Vec3,
    v_axis: Vec3,
    salt: [i32; 2],
    is_dzus: bool,
}

fn nearest_nacelle(bl_in: f32) -> crate::stations::NacelleSpec {
    let [mut best, ..] = NACELLE_SPECS;
    let mut best_d = (bl_in - best.bl_in).abs();
    for spec in NACELLE_SPECS {
        let d = (bl_in - spec.bl_in).abs();
        if d < best_d {
            best = spec;
            best_d = d;
        }
    }
    best
}

fn panel_sheet_tone(loc: &Located<'_>, p: Vec3) -> f32 {
    let bounds = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
        .map(|dir| loc.set.bound(loc.at, dir, PANEL_REACH_CELLS));
    let [Some(a), Some(b), Some(c), Some(d)] = bounds else {
        return grid_sheet_tone(p);
    };
    let [s0, s1] = loc.salt;
    let key = Vec3::new(
        a.wrapping_mul(31).wrapping_add(b) as f32 * 0.731,
        c.wrapping_mul(17).wrapping_add(d) as f32 * 0.593,
        (s0 * 7 + s1) as f32 * 1.37,
    );
    noise::value(key * 1.91 + Vec3::new(11.3, 5.7, 2.9))
}

fn grid_sheet_tone(p: Vec3) -> f32 {
    let cell = Vec3::new(
        (p.x / 0.85).floor(),
        (p.y / 0.90).floor(),
        (p.z / 0.65).floor(),
    );
    noise::value(cell * 1.37 + Vec3::splat(0.5))
}

fn shape(
    hit: Hit,
    u_axis: Vec3,
    v_axis: Vec3,
    n: Vec3,
    footprint_in: f32,
    is_dzus: bool,
) -> Relief {
    let d = hit.distance_in;
    let width = SEAM_WIDTH_IN.max(footprint_in);
    let seam = (1.0 - smooth(0.5 * width, 0.5 * width + footprint_in, d)) * (SEAM_WIDTH_IN / width);
    let half = (1.5 * footprint_in).max(SEAM_WIDTH_IN);
    let slope = if d < half {
        SEAM_DEPTH_IN * (SEAM_WIDTH_IN / half) * 6.0 * (d / half) * (1.0 - d / half) / half
    } else {
        0.0
    };
    let away = u_axis * hit.away.x + v_axis * hit.away.y;
    let uphill = (away - n * n.dot(away)).normalize_or_zero();

    let (offset_in, pitch_in, radius_in, dimple_depth) = if is_dzus {
        (DZUS_OFFSET_IN, DZUS_PITCH_IN, DZUS_RADIUS_IN, 0.007)
    } else {
        (RIVET_OFFSET_IN, RIVET_PITCH_IN, RIVET_RADIUS_IN, 0.004)
    };
    let row = d - offset_in;
    let phase = (hit.along_in / pitch_in).fract() - 0.5;
    let along = phase * pitch_in;
    let dot = Vec2::new(row, along).length();
    let rivet_raw = 1.0
        - smooth(
            radius_in - 0.5 * footprint_in,
            radius_in + 0.5 * footprint_in,
            dot,
        );
    let rivet = rivet_raw * (radius_in / radius_in.max(footprint_in * 0.5));
    let radial = hit.away * row + hit.along * along;
    let pressed = dimple(radial, footprint_in, dimple_depth);
    let grad_3d = u_axis * pressed.x + v_axis * pressed.y;
    let tangent_grad = grad_3d - n * n.dot(grad_3d);

    Relief {
        seam,
        gap: 0.0,
        rivet,
        gradient: uphill * slope + tangent_grad,
        distance_in: d,
        sheet_tone: 0.5,
    }
}

/// Shallow circular flush-rivet / Dzus dimple gradient, conserving displaced
/// volume as texels coarsen across mip levels.
fn dimple(radial: Vec2, footprint_in: f32, depth_in: f32) -> Vec2 {
    const RADIUS_IN: f32 = 0.22;
    let radius = RADIUS_IN.hypot(0.5 * footprint_in);
    let r = radial.length() / radius;
    if r >= 1.0 {
        return Vec2::ZERO;
    }
    let depth = depth_in * (RADIUS_IN / radius).powi(2);
    radial * (6.0 * depth * (1.0 - r) / radius.powi(2))
}
