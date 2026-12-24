//! Stuffed cushions, contoured headrests, and draped quilting shared by the flight-deck and
//! mission-cabin interiors.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::mesh::{Inside, MeshBuilder};

/// Points round each cushion section.
const SECTION_POINTS: u32 = 24;

/// One section of a cushion: its centre and two perpendicular half-extents, metres.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Section {
    /// Section centre.
    pub(crate) centre: Vec3,
    /// Half-extent across the cushion.
    pub(crate) across: Vec3,
    /// Half-extent through the cushion's thickness.
    pub(crate) through: Vec3,
}

impl Section {
    /// Point of the rounded outline at `angle` from the across direction toward the through one.
    fn rim(&self, angle: f32) -> Vec3 {
        let (sin, cos) = angle.sin_cos();
        let round = |v: f32| v.signum() * v.abs().powf(0.55);
        self.centre + self.across * round(cos) + self.through * round(sin)
    }
}

/// Lofts a closed cushion through `sections` with rounded rectangular outlines. Its `u` runs
/// along the cushion and its `v` round it, metres from the middle of the edge `across` points
/// to, so that cloth laid by them follows the cushion's curve and is joined on the far edge.
pub(crate) fn cushion(mesh: &mut MeshBuilder, sections: &[Section]) {
    let rings: Vec<Vec<Vec3>> = sections
        .iter()
        .map(|s| {
            (0..SECTION_POINTS)
                .map(|i| s.rim(TAU * (0.5 + i as f32 / SECTION_POINTS as f32)))
                .collect()
        })
        .collect();
    let first = mesh.vertex_count();
    mesh.loft(&rings, true, Inside::Axis);
    mesh.centre_girth(first, rings.len(), SECTION_POINTS as usize + 1);
}

/// How full a cushion is at `t` along its length: rounded ends, pinched at `seams` stitch lines.
fn fullness(t: f32, seams: u32) -> f32 {
    let end = (t.min(1.0 - t) / 0.09).clamp(0.0, 1.0);
    let rounded = 0.42 + 0.58 * (1.0 - (1.0 - end) * (1.0 - end)).max(0.0).sqrt();
    let phase = t * (seams + 1) as f32;
    let from_seam = (phase - phase.round()).abs();
    let interior = phase.round() >= 1.0 && phase.round() <= seams as f32;
    let pinch = if interior {
        0.16 * (1.0 - from_seam / 0.07).max(0.0)
    } else {
        0.0
    };
    rounded - pinch
}

/// Straight cushion along `length` from `start`, stitched across at `seams` places.
pub(crate) fn pad(
    mesh: &mut MeshBuilder,
    start: Vec3,
    length: Vec3,
    across: Vec3,
    through: Vec3,
    seams: u32,
) {
    tapered_pad(mesh, [start, start + length], [across; 2], through, seams);
}

/// [`pad`] between two `ends` whose half-width changes from one end to the other.
pub(crate) fn tapered_pad(
    mesh: &mut MeshBuilder,
    ends: [Vec3; 2],
    across: [Vec3; 2],
    through: Vec3,
    seams: u32,
) {
    let steps = seams.saturating_mul(12).saturating_add(20);
    let ([start, end], [wide, narrow]) = (ends, across);
    let sections: Vec<Section> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let full = fullness(t, seams);
            Section {
                centre: start.lerp(end, t),
                across: wide.lerp(narrow, t) * (0.86 + 0.14 * full),
                through: through * full,
            }
        })
        .collect();
    cushion(mesh, &sections);
}

/// Crescent headrest: a roll along `across` whose ends curl `[up, forward]` round the head, in
/// units of the `up` and `forward` half-extents.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Headrest {
    pub(crate) centre: Vec3,
    pub(crate) across: Vec3,
    pub(crate) up: Vec3,
    pub(crate) forward: Vec3,
    pub(crate) curl: [f32; 2],
}

impl Headrest {
    /// The whole stuffed roll.
    pub(crate) fn build(self, mesh: &mut MeshBuilder) {
        cushion(mesh, &self.sections(1.0, 1.0));
    }

    /// A band wrapped round the middle `share` of the span.
    pub(crate) fn band(self, mesh: &mut MeshBuilder, share: f32) {
        cushion(mesh, &self.sections(share, 1.035));
    }

    /// Path of a strap laid over the roll at `s` of the half-span, from its front to its back.
    pub(crate) fn over(self, s: f32) -> Vec<Vec3> {
        const STEPS: u32 = 10;
        let section = self.section(s, 1.05);
        (0..=STEPS)
            .map(|i| section.rim(1.75 - 3.2 * i as f32 / STEPS as f32))
            .collect()
    }

    /// Sections over the middle `share` of the span, `grown` past the roll's own size.
    fn sections(self, share: f32, grown: f32) -> Vec<Section> {
        const STEPS: u32 = 32;
        // Closer together towards the ends, where the roll closes.
        (0..=STEPS)
            .map(|i| {
                let t = (i as f32 / STEPS as f32 - 0.5) * PI;
                self.section(share * t.sin(), grown)
            })
            .collect()
    }

    fn section(self, s: f32, grown: f32) -> Section {
        let [curl_up, curl_fwd] = self.curl;
        let sweep = s * s;
        let end = ((1.0 - s.abs()) / 0.16).clamp(0.0, 1.0);
        let round = 0.05 + 0.95 * (1.0 - (1.0 - end) * (1.0 - end)).max(0.0).sqrt();
        Section {
            centre: self.centre
                + self.across * s
                + self.up * (curl_up * sweep)
                + self.forward * (curl_fwd * sweep),
            across: self.up * ((0.88 + 0.22 * sweep) * round * grown),
            through: self.forward * (round * grown),
        }
    }
}

/// Small inward sag of hung quilting at `(u, v)` metres along the panel: vertical folds that die
/// out toward the stitched seams every `pitch` metres.
pub(crate) fn drape_m(u: f32, v: f32, pitch: f32) -> f32 {
    let cell = |x: f32| {
        let t = (x / pitch).rem_euclid(1.0);
        (4.0 * t * (1.0 - t)).max(0.0).sqrt()
    };
    let folds = 0.5 + 0.5 * (u * 23.0 + 1.7 * (v * 5.0).sin()).sin();
    0.010 * cell(u) * cell(v) + 0.004 * folds * cell(u)
}

/// Hole in a quilted lining, in the lining's own `(u, v)` inches.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Opening {
    /// Hole centre.
    pub(crate) centre: Vec2,
    /// Half-width and half-height.
    pub(crate) half: Vec2,
    /// Whether the hole is oval rather than a rounded rectangle.
    pub(crate) oval: bool,
}

impl Opening {
    /// Superellipse radius of `p`: below 1 inside the hole.
    fn metric(self, p: Vec2) -> f32 {
        let n = if self.oval { 2.0 } else { 5.0 };
        let q = (p - self.centre).abs() / self.half;
        (q.x.powf(n) + q.y.powf(n)).powf(1.0 / n)
    }

    /// `p`, moved out to the rim when it lies inside the hole.
    fn clear(self, p: Vec2) -> Vec2 {
        let m = self.metric(p);
        if m >= 1.0 {
            p
        } else if m < 1e-3 {
            self.centre + Vec2::new(self.half.x, 0.0)
        } else {
            self.centre + (p - self.centre) / m
        }
    }
}

/// Extent of a quilted lining: `(u, v)` corner points in inches and the mesh and quilt pitches.
#[derive(Clone, Copy, Debug)]
pub(crate) struct QuiltSpan {
    /// Lowest `(u, v)`.
    pub(crate) from: Vec2,
    /// Highest `(u, v)`.
    pub(crate) to: Vec2,
    /// Longest mesh cell edge, inches.
    pub(crate) step: f32,
    /// Distance between stitched seams, metres.
    pub(crate) pitch_m: f32,
    /// Depth of the folds: 1 for hung blankets, 0 for a hard panel.
    pub(crate) relief: f32,
}

/// Meshes hung quilting over a surface given as `(u, v) -> (point, inward normal)`, leaving
/// `openings` clear.
pub(crate) fn quilt(
    mesh: &mut MeshBuilder,
    span: QuiltSpan,
    openings: &[Opening],
    surface: impl Fn(Vec2) -> (Vec3, Vec3),
) {
    let size = span.to - span.from;
    let nu = (size.x.abs() / span.step).ceil().clamp(1.0, 2000.0) as u32;
    let nv = (size.y.abs() / span.step).ceil().clamp(1.0, 2000.0) as u32;
    let hung = |p: Vec2| {
        let (base, inward) = surface(p);
        base + inward * (span.relief * drape_m(p.x * 0.0254, p.y * 0.0254, span.pitch_m))
    };
    let mut rows: Vec<Vec<(u32, bool)>> = Vec::with_capacity(nu.wrapping_add(1) as usize);
    for i in 0..=nu {
        let mut row = Vec::with_capacity(nv.wrapping_add(1) as usize);
        for j in 0..=nv {
            let grid = Vec2::new(i as f32 / nu as f32, j as f32 / nv as f32);
            let raw = span.from + size * grid;
            let hidden = openings.iter().any(|o| o.metric(raw) < 1.0);
            let p = openings.iter().fold(raw, |p, o| o.clear(p));
            let (_, inward) = surface(p);
            let e = 0.35_f32;
            let du = hung(p + Vec2::X * e) - hung(p - Vec2::X * e);
            let dv = hung(p + Vec2::Y * e) - hung(p - Vec2::Y * e);
            let n = du.cross(dv).normalize_or(inward);
            let n = if n.dot(inward) < 0.0 { -n } else { n };
            row.push((mesh.push_vertex(hung(p), n, p * 0.0254), hidden));
        }
        rows.push(row);
    }
    let middle = span.from + size * 0.5;
    for (i, pair) in rows.windows(2).enumerate() {
        let [near, far] = pair else { continue };
        for (j, (a, b)) in near.windows(2).zip(far.windows(2)).enumerate() {
            let (&[(a0, ha0), (a1, ha1)], &[(b0, hb0), (b1, hb1)]) = (a, b) else {
                continue;
            };
            if ha0 && ha1 && hb0 && hb1 {
                continue;
            }
            let at = span.from + size * Vec2::new(i as f32 / nu as f32, j as f32 / nv as f32);
            let (_, inward) = surface(at + (middle - at) * 1e-3);
            let _ = mesh.push_oriented([a0, b0, b1], inward);
            let _ = mesh.push_oriented([a0, b1, a1], inward);
        }
    }
}

/// Padded run between `ends`, `across` by `through` in half-section, pinched every `pitch_m`.
pub(crate) fn padded_run(
    mesh: &mut MeshBuilder,
    ends: [Vec3; 2],
    across: Vec3,
    through: Vec3,
    pitch_m: f32,
    slack: f32,
) {
    let [start, end] = ends;
    let length = start.distance(end);
    let bays = (length / pitch_m).round().clamp(1.0, 64.0);
    let steps = (bays as u32).saturating_mul(12);
    let droop = through.normalize_or_zero() * slack;
    let sections: Vec<Section> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let along = t * bays;
            let swell = (std::f32::consts::PI * along.fract())
                .sin()
                .max(0.0)
                .powf(0.35);
            let crease = 0.012 * (along * 17.0).sin();
            Section {
                centre: start.lerp(end, t) + droop * swell,
                across: across * (0.93 + 0.07 * swell + crease),
                through: through * (0.86 + 0.14 * swell - crease),
            }
        })
        .collect();
    cushion(mesh, &sections);
}
