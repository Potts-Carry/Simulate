//! Panel seams and the flush rivet rows beside them: their relief, the dirt
//! that settles in them and the shadow they hold, from the traced breaks of
//! `panel_lines` placed on the skin.
//!
//! Rivets: Lockheed flush-riveted the P-38's outer skin. One row each side
//! of a seam at about 1 in pitch and 0.4 in edge distance, judged by eye on
//! NARA 196367 (an unpainted nose, no scale in frame); not a sourced
//! drawing value.

use glam::{Vec2, Vec3};

use super::anchors::{Anchors, M_PER_IN};
use super::noise;
use super::panel_lines;
use super::panels::{Hit, LineSet};
use super::weathering::smooth;

/// Width of a panel seam's gap, inches.
const SEAM_WIDTH_IN: f32 = 0.03;
/// Depth of a seam's groove, inches.
const SEAM_DEPTH_IN: f32 = 0.02;
/// Rivet row offset from the seam, pitch and head radius, inches.
const RIVET_OFFSET_IN: f32 = 0.4;
const RIVET_PITCH_IN: f32 = 1.0;
const RIVET_RADIUS_IN: f32 = 0.08;
/// The turbosupercharger wheel's centre in the traced plan view (the
/// circle at FS 203–216): the nacelle's breaks forward of the radiators are
/// carried with the airframe's own turbo, so they stay on its nacelle
/// wherever the geometry puts it.
const TRACED_TURBO_FS: f32 = 209.5;
/// Stations over which that carry fades out, ahead of the radiators.
const NACELLE_CARRY_FS: (f32, f32) = (235.0, 265.0);

/// How seams and rivets mark a point of the skin.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Relief {
    /// Share of the texel a seam's dark gap covers.
    pub(crate) seam: f32,
    /// Share of the texel a rivet head covers.
    pub(crate) rivet: f32,
    /// Gradient of the skin height in the tangent plane, in aircraft axes.
    pub(crate) gradient: Vec3,
    /// Distance to the nearest seam, inches; wear concentrates near seams.
    pub(crate) distance_in: f32,
    /// Fresh paint over the whole panel, `0..1`: a panel taken off and
    /// repainted, darker than the faded skin round it, as on 43-2239's nose
    /// (USMC 127-GR-8-72001).
    pub(crate) touch_up: f32,
    /// Deterministic per-panel Alclad sheet reflectance index in `0..1`,
    /// varying cleanly from panel to panel across traced seams and sheet grids.
    pub(crate) sheet_tone: f32,
}

impl Relief {
    const NONE: Self = Self {
        seam: 0.0,
        rivet: 0.0,
        gradient: Vec3::ZERO,
        distance_in: f32::INFINITY,
        touch_up: 0.0,
        sheet_tone: 0.5,
    };
}

/// The traced breaks, ready to look up.
#[derive(Clone, Debug)]
pub(crate) struct Seams {
    wing: LineSet,
    boom_top: LineSet,
    gondola_top: LineSet,
    boom_side: LineSet,
    gondola_side: LineSet,
    fin_side: LineSet,
}

impl Seams {
    pub(crate) fn new(anchors: &Anchors) -> Self {
        let inches = Vec2::splat(6.0);
        Self {
            wing: LineSet::projected(panel_lines::WING, inches, |[ws, fraction]| {
                let (lead, trail) = anchors.wing_chord(ws * M_PER_IN)?;
                let y = lead + fraction * (trail - lead);
                Some(Vec2::new(ws, anchors.fs_in(y)))
            }),
            boom_top: LineSet::new(panel_lines::BOOM_TOP, inches),
            gondola_top: LineSet::new(panel_lines::GONDOLA_TOP, inches),
            boom_side: LineSet::new(panel_lines::BOOM_SIDE, inches),
            gondola_side: LineSet::new(panel_lines::GONDOLA_SIDE, inches),
            fin_side: LineSet::new(panel_lines::FIN_SIDE, inches),
        }
    }

    /// The table a point of part `path` consults, and where it is in it.
    fn locate(&self, anchors: &Anchors, path: &str, p: Vec3, n: Vec3) -> Option<Located<'_>> {
        let top = n.z > n.x.abs();
        let set = if path.contains("/Wing/") {
            &self.wing
        } else if path.contains("VerticalFins") || path.contains("Rudder") {
            &self.fin_side
        } else if path.contains("/Booms/") {
            if top { &self.boom_top } else { &self.boom_side }
        } else if path.contains("/Gondola/") {
            if top {
                &self.gondola_top
            } else {
                &self.gondola_side
            }
        } else {
            return None;
        };
        let mut fs = anchors.fs_in(p.y);
        if path.contains("/Booms/") {
            let turbo = anchors.turbo.iter().find(|t| t.x * p.x > 0.0);
            if let Some(turbo) = turbo {
                let shift = anchors.fs_in(turbo.y) - TRACED_TURBO_FS;
                fs -= shift * smooth(NACELLE_CARRY_FS.1, NACELLE_CARRY_FS.0, fs);
            }
        }
        let side = p.x.signum() as i32;
        if path.contains("/Wing/") {
            return Some(Located {
                set,
                at: Vec2::new(p.x / M_PER_IN, fs),
                u_axis: Vec3::X,
                v_axis: Vec3::NEG_Y,
                salt: [1, side],
            });
        }
        // Side lines were traced on the port side; the starboard side mirrors them.
        let (v, v_axis, table) = if top {
            (p.x / M_PER_IN, Vec3::X, 2)
        } else {
            (anchors.wl_in(p.z), Vec3::Z, 3)
        };
        Some(Located {
            set,
            at: Vec2::new(fs, v),
            u_axis: Vec3::NEG_Y,
            v_axis,
            salt: [table, side],
        })
    }

    /// The relief at `p` (normal `n`) of part `path`, a texel `footprint_in`
    /// wide.
    pub(crate) fn relief(
        &self,
        anchors: &Anchors,
        path: &str,
        p: Vec3,
        n: Vec3,
        footprint_in: f32,
    ) -> Relief {
        let Some(at) = self.locate(anchors, path, p, n) else {
            return Relief {
                sheet_tone: grid_sheet_tone(p),
                ..Relief::NONE
            };
        };
        let mut relief = at.set.nearest(at.at).map_or(Relief::NONE, |hit| {
            shape(hit, at.u_axis, at.v_axis, n, footprint_in)
        });
        let (touch_up, sheet_tone) = panel_variation(&at, p);
        relief.touch_up = touch_up;
        relief.sheet_tone = sheet_tone;
        relief
    }
}

/// Where a point lies in the table it consults.
struct Located<'a> {
    set: &'a LineSet,
    at: Vec2,
    u_axis: Vec3,
    v_axis: Vec3,
    /// Which table and which side, so mirrored panels repaint independently.
    salt: [i32; 2],
}

/// Share of closed panels repainted after they were off.
const REPAINTED: f32 = 0.3;
/// Grid cells searched for a panel's bounding breaks.
const PANEL_REACH_CELLS: i32 = 10;

/// Deterministic per-panel `(touch_up, sheet_tone)`: closed panels enclosed by
/// four traced breaks share one constant tone to their seams; open regions fall
/// back to a coarse riveted-sheet grid so Alclad panels still vary across skin
/// sheets without inventing fake repaint patches on camouflaged airframes.
fn panel_variation(at: &Located<'_>, p: Vec3) -> (f32, f32) {
    let bounds = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
        .map(|dir| at.set.bound(at.at, dir, PANEL_REACH_CELLS));
    let [Some(a), Some(b), Some(c), Some(d)] = bounds else {
        return (0.0, grid_sheet_tone(p));
    };
    let key = Vec3::new(
        a.wrapping_mul(31).wrapping_add(b) as f32 * 0.731,
        c.wrapping_mul(17).wrapping_add(d) as f32 * 0.593,
        (at.salt[0] * 7 + at.salt[1]) as f32 * 1.37,
    );
    let h = noise::value(key + Vec3::splat(0.5));
    let touch_up = if h < REPAINTED { 1.0 } else { 0.0 };
    let sheet_tone = noise::value(key * 1.91 + Vec3::new(11.3, 5.7, 2.9));
    (touch_up, sheet_tone)
}

/// Coarse sheet-panel hash (~0.75 m x 0.65 m skin sheets) for surfaces outside
/// closed traced panel boundaries.
fn grid_sheet_tone(p: Vec3) -> f32 {
    let cell = Vec3::new(
        (p.x / 0.75).floor(),
        (p.y / 0.65).floor(),
        (p.z / 0.55).floor(),
    );
    noise::value(cell * 1.37 + Vec3::splat(0.5))
}

/// The seam and rivets of `hit`, the table's axes lying along `u_axis` and
/// `v_axis`.
fn shape(hit: Hit, u_axis: Vec3, v_axis: Vec3, n: Vec3, footprint_in: f32) -> Relief {
    let d = hit.distance_in;
    let width = SEAM_WIDTH_IN.max(footprint_in);
    // A gap narrower than the texel is widened and dimmed in proportion, so
    // the skin keeps its average tone at every mip.
    let seam = (1.0 - smooth(0.5 * width, 0.5 * width + footprint_in, d)) * (SEAM_WIDTH_IN / width);
    let half = (1.5 * footprint_in).max(SEAM_WIDTH_IN);
    let slope = if d < half {
        SEAM_DEPTH_IN * (SEAM_WIDTH_IN / half) * 6.0 * (d / half) * (1.0 - d / half) / half
    } else {
        0.0
    };
    let away = u_axis * hit.away.x + v_axis * hit.away.y;
    let uphill = (away - n * n.dot(away)).normalize_or_zero();
    let row = d - RIVET_OFFSET_IN;
    let phase = (hit.along_in / RIVET_PITCH_IN).fract() - 0.5;
    let along = phase * RIVET_PITCH_IN;
    let dot = Vec2::new(row, along).length();
    let rivet = 1.0
        - smooth(
            RIVET_RADIUS_IN - 0.5 * footprint_in,
            RIVET_RADIUS_IN + 0.5 * footprint_in,
            dot,
        );
    let radial = hit.away * row + hit.along * along;
    let pressed = dimple(radial, footprint_in);
    let gradient = u_axis * pressed.x + v_axis * pressed.y;
    Relief {
        seam,
        rivet: rivet * (RIVET_RADIUS_IN / RIVET_RADIUS_IN.max(footprint_in * 0.5)),
        gradient: uphill * slope + gradient - n * n.dot(gradient),
        distance_in: d,
        touch_up: 0.0,
        sheet_tone: 0.5,
    }
}

/// A shallow depression around a flush head, with a level centre. The depth
/// and shoulder are visual estimates. Broaden the shoulder for coarse texels
/// and conserve displaced volume so distant rows lose their specular glints.
fn dimple(radial: Vec2, footprint_in: f32) -> Vec2 {
    const RADIUS_IN: f32 = 0.21;
    const DEPTH_IN: f32 = 0.009;
    let radius = RADIUS_IN.hypot(0.5 * footprint_in);
    let r = radial.length() / radius;
    if r >= 1.0 {
        return Vec2::ZERO;
    }
    let depth = DEPTH_IN * (RADIUS_IN / radius).powi(2);
    radial * (6.0 * depth * (1.0 - r) / radius.powi(2))
}
