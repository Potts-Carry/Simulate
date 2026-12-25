//! Blends the compressor intake arch and the oil-cooler chin into the round engine cowl, so
//! each nacelle is one continuous skin as in the `ext_09` close-up.
//!
//! Offsets are `(x, z)` metres from the cowl section's centre. The arch, the chin, and the cowl
//! are all star-shaped about that centre, so their union is the larger reach along each ray.

use glam::{Vec2, Vec3};

use super::intakes::{CHIN_CENTRE_M, CHIN_MOUTH_AFT_IN, INTAKE_CENTRE_M, INTAKE_MOUTH_AFT_IN};
use super::nacelle_point;
use crate::drawing::{INCH_M, bl_to_x, fs_to_y, wl_to_z};
use crate::mesh::{Inside, MeshBuilder};
use crate::stations::NacelleSpec;

/// Width of the fillet between the cowl and the intake arch, metres.
const ARCH_FILLET_M: f32 = 0.09;
/// Width of the fillet between the cowl and the oil-cooler chin, metres.
const CHIN_FILLET_M: f32 = 0.18;
/// Length of plain cowl ring kept in front of the oil-cooler step, inches.
pub(super) const STEP_GAP_IN: f32 = 0.05;
/// Radius of the spinner that fills the cowl front, metres.
const SPINNER_RADIUS_M: f32 = 0.400;

/// One fairing station: distance aft of the mouth, half-axes, and centre height, metres.
type FairingRow = [f32; 4];

const ARCH_ROWS: [FairingRow; 7] = [
    [0.0, 0.3725, 0.200, INTAKE_CENTRE_M],
    [0.10, 0.404, 0.226, 0.5905],
    [0.25, 0.438, 0.256, 0.5725],
    [0.45, 0.478, 0.296, 0.5365],
    [0.70, 0.514, 0.340, 0.4905],
    [0.95, 0.534, 0.374, 0.4445],
    [1.25, 0.538, 0.390, 0.3905],
];
const CHIN_ROWS: [FairingRow; 6] = [
    [0.0, 0.312, 0.084, -CHIN_CENTRE_M],
    [0.10, 0.352, 0.120, -0.6095],
    [0.28, 0.400, 0.160, -0.5995],
    [0.55, 0.440, 0.190, -0.5695],
    [0.90, 0.460, 0.200, -0.5295],
    [1.25, 0.450, 0.180, -0.4895],
];

/// An intake mouth opening as an ellipse in the cowl's cross-section plane.
#[derive(Clone, Copy)]
pub(super) struct MouthEllipse {
    centre_z: f32,
    half_axes: Vec2,
}

impl MouthEllipse {
    /// Compressor intake opening, out to the outside of its rolled lip.
    pub(super) const INTAKE: Self = Self {
        centre_z: INTAKE_CENTRE_M,
        half_axes: Vec2::new(0.3725, 0.200),
    };
    /// Oil-cooler opening, out to the outside of its rolled lip.
    pub(super) const CHIN: Self = Self {
        centre_z: -CHIN_CENTRE_M,
        half_axes: Vec2::new(0.312, 0.084),
    };

    /// Reaches at which the ray along `dir` enters and leaves the opening, with a flag for a
    /// real crossing. A ray that misses returns its closest reach twice.
    fn crossing(self, dir: Vec2, thrust_z: f32) -> (f32, f32, bool) {
        let d = dir / self.half_axes;
        let c = Vec2::new(0.0, self.centre_z + thrust_z) / self.half_axes;
        let aa = d.length_squared().max(1e-9);
        let mid = d.dot(c) / aa;
        let disc = mid * mid - (c.length_squared() - 1.0) / aa;
        if disc <= 0.0 || mid <= 0.0 {
            return (mid.max(0.0), mid.max(0.0), false);
        }
        let half = disc.sqrt();
        (mid - half, mid + half, true)
    }
}

/// Height of the thrust line above the section centre, metres.
fn thrust_offset(spec: &NacelleSpec, mid_wl_in: f32) -> f32 {
    (spec.thrust_wl_in - mid_wl_in) * INCH_M
}

/// Fuselage station of the cowl's front edge, inches.
pub(super) fn cowl_front_fs(spec: &NacelleSpec) -> f32 {
    spec.prop_disk_fs_in + INTAKE_MOUTH_AFT_IN
}

/// Fuselage station of the oil-cooler mouth, where the skin steps down, inches.
pub(super) fn chin_step_fs(spec: &NacelleSpec) -> f32 {
    spec.prop_disk_fs_in + CHIN_MOUTH_AFT_IN
}

/// Moves a plain cowl offset out to the skin that also covers the intake arch and the chin.
pub(super) fn faired_offset(
    spec: &NacelleSpec,
    fs_in: f32,
    mid_wl_in: f32,
    cowl_offset: Vec2,
) -> Vec2 {
    let reach = cowl_offset.length();
    if reach < 1e-4 {
        return cowl_offset;
    }
    let dir = cowl_offset / reach;
    let thrust_z = thrust_offset(spec, mid_wl_in);
    let mut out = reach;
    let arch_aft = (fs_in - cowl_front_fs(spec)) * INCH_M;
    if dir.y > 0.0
        && let Some(row) = fairing_row(&ARCH_ROWS, arch_aft)
    {
        let arch = fairing_reach(row, dir, thrust_z);
        out = blend(out, arch, ARCH_FILLET_M, fade(arch_aft, 0.75, 1.25));
    }
    let chin_aft = (fs_in - chin_step_fs(spec) + 0.4 * STEP_GAP_IN) * INCH_M;
    if chin_aft < 0.0 {
        let (near, _, hit) = MouthEllipse::CHIN.crossing(dir, thrust_z);
        if hit {
            out = out.min(near);
        }
    } else if dir.y < 0.0
        && let Some(row) = fairing_row(&CHIN_ROWS, chin_aft)
    {
        let chin = fairing_reach(row, dir, thrust_z);
        let settled = 1.0 - fade(chin_aft, 0.0, 0.30);
        let fillet = 0.04 + (CHIN_FILLET_M - 0.04) * settled;
        out = blend(out, chin, fillet, fade(chin_aft, 0.45, 1.25));
    }
    dir * out
}

/// Weight falling smoothly from one at `from` to zero at `to`.
fn fade(aft: f32, from: f32, to: f32) -> f32 {
    let t = ((aft - from) / (to - from)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Larger of two reaches with a fillet where they are close; `weight` retires the fairing.
fn blend(cowl: f32, fairing: f32, fillet: f32, weight: f32) -> f32 {
    let near = ((fillet - (cowl - fairing).abs()) / fillet).max(0.0);
    let union = cowl.max(fairing) + 0.25 * near * near * fillet;
    cowl + (union - cowl) * weight
}

fn fairing_row(rows: &[FairingRow], aft: f32) -> Option<FairingRow> {
    if aft < 0.0 && aft > -1e-3 {
        return rows.first().copied();
    }
    rows.windows(2).find_map(|pair| {
        let &[a, b] = pair else { return None };
        let [from, to] = [a, b].map(|[at, ..]| at);
        (aft >= from && aft <= to).then(|| {
            let t = (aft - from) / (to - from).max(1e-6);
            std::array::from_fn(|i| {
                let [p, q] = [a, b].map(|row| row.get(i).copied().unwrap_or(0.0));
                p + (q - p) * t
            })
        })
    })
}

/// Reach along `dir` to the edge of an intake fairing: a half ellipse on upright cheeks.
fn fairing_reach([_, half_w, half_h, centre_z]: FairingRow, dir: Vec2, thrust_z: f32) -> f32 {
    let centre = centre_z + thrust_z;
    let outward = centre.signum();
    // The arch stands on upright cheeks; the chin's sides lean in under the cowl.
    let pinch_at_centre = if outward > 0.0 { 0.18 } else { 0.45 };
    let covers = |r: f32| {
        let p = dir * r;
        let above = (p.y - centre) * outward;
        if above >= 0.0 {
            (p / Vec2::new(half_w, half_h) - Vec2::new(0.0, centre / half_h)).length() <= 1.0
        } else {
            let pinch = (above / centre.abs().max(0.1)).powi(2);
            p.x.abs() <= half_w * (1.0 - pinch_at_centre * pinch)
        }
    };
    let (mut lo, mut hi) = (0.0_f32, 1.6_f32);
    for _ in 0..18 {
        let mid = 0.5 * (lo + hi);
        if covers(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Closes the flat front around the compressor intake, and the step around the oil-cooler
/// mouth, leaving both openings clear. `angles` are the columns of the skin behind.
pub(super) fn add_mouth_faces(
    cowl: &mut MeshBuilder,
    spec: &NacelleSpec,
    front_angles: &[f32],
    step_angles: &[f32],
) {
    let step = chin_step_fs(spec);
    let spinner = |_: f32| SPINNER_RADIUS_M;
    let before_step = |theta: f32| section_reach(spec, step - STEP_GAP_IN, theta).0;
    add_face(
        cowl,
        spec,
        cowl_front_fs(spec),
        front_angles,
        MouthEllipse::INTAKE,
        &spinner,
    );
    add_face(
        cowl,
        spec,
        step,
        step_angles,
        MouthEllipse::CHIN,
        &before_step,
    );
}

/// Reach and direction of the finished skin at `(fs_in, theta)` about the thrust line.
fn section_reach(spec: &NacelleSpec, fs_in: f32, theta: f32) -> (f32, Vec2) {
    let p = nacelle_point(spec, fs_in, theta);
    let offset = Vec2::new(p.x - bl_to_x(spec.bl_in), p.z - wl_to_z(spec.thrust_wl_in));
    (offset.length(), offset.normalize_or(Vec2::Y))
}

fn add_face(
    cowl: &mut MeshBuilder,
    spec: &NacelleSpec,
    fs_in: f32,
    angles: &[f32],
    mouth: MouthEllipse,
    inner: &dyn Fn(f32) -> f32,
) {
    let hub = Vec3::new(
        bl_to_x(spec.bl_in),
        fs_to_y(fs_in),
        wl_to_z(spec.thrust_wl_in),
    );
    let mut rows: [Vec<Vec3>; 4] = std::array::from_fn(|_| Vec::with_capacity(angles.len()));
    for &theta in angles {
        let (outer, dir) = section_reach(spec, fs_in, theta);
        let start = inner(theta).min(outer);
        let (near, far, _) = mouth.crossing(dir, 0.0);
        let reaches = [
            start,
            near.clamp(start, outer),
            far.clamp(start, outer),
            outer,
        ];
        for (row, reach) in rows.iter_mut().zip(reaches) {
            row.push(hub + Vec3::new(dir.x * reach, 0.0, dir.y * reach));
        }
    }
    let ahead = Inside::Point(hub - Vec3::Y);
    let [start, near, far, outer] = rows;
    cowl.loft_open(&[start, near], ahead);
    cowl.loft_open(&[far, outer], ahead);
}
