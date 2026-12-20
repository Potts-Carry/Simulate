//! Wing-root fillets: a concave blend lofted along the chord where the wing's upper skin
//! meets the gondola and each side of the booms. Each section is a quadratic curve from a
//! point on the body skin to a point on the wing skin, so both ends lie on the surfaces
//! they join instead of a solid poking through them.

use std::f32::consts::PI;

use glam::Vec3;

use crate::airframe::WING_CHORD_STEPS;
use crate::drawing::{STAB_CHORD_IN, STAB_LE_FS_IN, fs_to_y};
use crate::gondola::gondola_point;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::{
    BOOM_X, HTAIL_Z, NEUTRAL_GRAY, OLIVE_DRAB, RUDDER_HINGE_Y, boom_point, interpolate_fin,
    wing_surface_point,
};

/// Chordwise sections per fillet (the wing loft's own cosine spacing, so the fillet's
/// wing edge runs along the wing mesh's chord lines) and points per section.
const CHORD_STEPS: usize = WING_CHORD_STEPS;
const CURVE_STEPS: usize = 6;
/// Fillet radius at the leading and trailing edges: the Karman fairing swells aft.
const RADIUS_LE_M: f32 = 0.05;
const RADIUS_TE_M: f32 = 0.16;

/// A body the wing passes through.
enum Body {
    Gondola,
    /// The boom on side `-1` (port) or `+1` (starboard).
    Boom(f32),
}

impl Body {
    fn centre_x(&self) -> f32 {
        match self {
            Self::Gondola => 0.0,
            Self::Boom(side) => side * BOOM_X,
        }
    }

    /// Skin point at angle `theta` from the top on the side facing `dir`.
    fn point(&self, dir: f32, y: f32, theta: f32) -> Vec3 {
        match self {
            Self::Gondola => gondola_point(y, dir * theta),
            Self::Boom(side) => boom_point(*side, y, dir * theta),
        }
    }

    /// Half-width off the centre at station `y` and height `z`, on the side facing `dir`.
    fn half_width(&self, dir: f32, y: f32, z: f32) -> f32 {
        (0..=96)
            .map(|i| self.point(dir, y, PI * i as f32 / 96.0))
            .min_by(|a, b| (a.z - z).abs().total_cmp(&(b.z - z).abs()))
            .map_or(0.0, |p| (p.x - self.centre_x()).abs())
    }
}

pub(crate) fn fillet_prims() -> Vec<P38MeshPrim> {
    let mut fillets = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        build_fillet(&mut fillets, &Body::Gondola, side, 0.55);
        // Inboard and outboard of the boom.
        for face in [-side, side] {
            build_fillet(
                &mut fillets,
                &Body::Boom(side),
                face,
                BOOM_X + face * side * 0.45,
            );
        }
    }
    vec![fixed(
        "/P38g/Wing/KarmanFillets",
        P38PartRole::WingStructure,
        OLIVE_DRAB,
        fillets,
    )]
}

/// Fillet on the `dir` side (`-1` towards `-x`) of `body`, starting the wing sample at
/// `|x| = guess_x` and settling on the body's skin.
fn build_fillet(mesh: &mut MeshBuilder, body: &Body, dir: f32, guess_x: f32) {
    let centre = body.centre_x();
    let x_sign = (centre + dir * 0.01).signum();
    let mut rows = Vec::with_capacity(CHORD_STEPS + 1);
    let mut inside = Vec3::ZERO;
    for i in 0..=CHORD_STEPS {
        let u = (0.5 * (1.0 - (PI * i as f32 / CHORD_STEPS as f32).cos())).clamp(0.01, 0.99);
        let guess = wing_surface_point(x_sign * guess_x, u, true);
        let half = body.half_width(dir, guess.y, guess.z);
        let corner_x = centre + dir * half;
        let wing_at = |x: f32| wing_surface_point(x, u, true);
        let corner = wing_at(corner_x);
        let r = RADIUS_LE_M + (RADIUS_TE_M - RADIUS_LE_M) * u;
        // Lifted a few millimetres so the edge stays clear of the wing's flat facets.
        let on_wing = wing_at(corner_x + dir * r) + Vec3::new(0.0, 0.0, 0.003);
        let up = corner.z + r;
        let on_body = Vec3::new(
            centre + dir * body.half_width(dir, corner.y, up),
            corner.y,
            up,
        );
        let control = Vec3::new(corner_x, corner.y, corner.z);
        rows.push(
            (0..=CURVE_STEPS)
                .map(|k| {
                    let t = k as f32 / CURVE_STEPS as f32;
                    on_body * (1.0 - t) * (1.0 - t)
                        + control * 2.0 * t * (1.0 - t)
                        + on_wing * t * t
                })
                .collect::<Vec<_>>(),
        );
        inside += control - Vec3::new(dir * 0.05, 0.0, 0.05);
    }
    let n = rows.len().max(1) as f32;
    mesh.loft_open(&rows, Inside::Point(inside / n));
}

/// Concave aerodynamic root fillets where the horizontal stabiliser meets each tail boom
/// and vertical fin (both upper olive and lower gray faces, inboard and outboard of both
/// booms), plus narrow dorsal/ventral fin-to-boom leading-edge root fairings.
pub(crate) fn tail_fillet_prims() -> Vec<P38MeshPrim> {
    let mut upper = MeshBuilder::new();
    let mut lower = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for dir in [-1.0_f32, 1.0] {
            build_tailplane_fillet(&mut upper, side, dir, 1.0);
            build_tailplane_fillet(&mut lower, side, dir, -1.0);
        }
        // Both dorsal and ventral fin-root fairings belong to the upper (OD 41 / Alclad)
        // fin scheme so the ventral fin shows no horizontal Neutral Gray stripe at its root.
        build_fin_boom_root(&mut upper, side, 1.0);
        build_fin_boom_root(&mut upper, side, -1.0);
    }
    vec![
        fixed(
            "/P38g/Empennage/TailFillets",
            P38PartRole::CabinExterior,
            OLIVE_DRAB,
            upper,
        ),
        fixed(
            "/P38g/Empennage/TailFilletsUnderside",
            P38PartRole::CabinExterior,
            NEUTRAL_GRAY,
            lower,
        ),
    ]
}

fn naca_thickness(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    5.0 * (0.2969 * u.sqrt() - 0.1260 * u - 0.3516 * u * u + 0.2843 * u.powi(3)
        - 0.1015 * u.powi(4))
}

fn fin_half_width(y: f32, z: f32) -> f32 {
    let (ly, ty, half_t) = interpolate_fin(z);
    let aft = ty.max(RUDDER_HINGE_Y);
    let chord = (ly - aft).max(0.02);
    let u = ((ly - y) / chord).clamp(0.0, 1.0);
    half_t * naca_thickness(u)
}

fn tail_wall_half_width(side: f32, dir: f32, y: f32, z: f32) -> f32 {
    let boom = Body::Boom(side).half_width(dir, y, z);
    let fin = fin_half_width(y, z);
    boom.max(fin)
}

fn build_tailplane_fillet(mesh: &mut MeshBuilder, side: f32, dir: f32, z_sign: f32) {
    const STEPS: usize = 16;
    let centre_x = side * BOOM_X;
    let mut rows = Vec::with_capacity(STEPS + 1);
    let mut inside = Vec3::ZERO;
    for i in 0..=STEPS {
        // Stay strictly within the fixed stabiliser chord ahead of the elevator hinge.
        let u = (0.5 * (1.0 - (PI * i as f32 / STEPS as f32).cos())).clamp(0.02, 0.96);
        let y = fs_to_y(STAB_LE_FS_IN + u * STAB_CHORD_IN);
        let z_stab = HTAIL_Z + z_sign * 0.066 * naca_thickness(u);
        let le_taper = ((u - 0.02) / 0.24).clamp(0.0, 1.0);
        let r_base = if z_sign > 0.0 {
            0.030 + 0.024 * u
        } else {
            (0.008 + 0.030 * le_taper) * (0.82 + 0.18 * u)
        };
        let wall_c = tail_wall_half_width(side, dir, y, z_stab);
        let z_wall = z_stab + z_sign * r_base;
        let wall_w = tail_wall_half_width(side, dir, y, z_wall);
        let wall_eps = if z_sign > 0.0 { 0.0018 } else { 0.0008 };
        let on_wall = Vec3::new(centre_x + dir * (wall_w + wall_eps), y, z_wall);
        let control = Vec3::new(centre_x + dir * wall_c, y, z_stab);
        let on_stab = Vec3::new(
            centre_x + dir * (wall_c + r_base),
            y,
            z_stab + z_sign * 0.0018,
        );
        rows.push(
            (0..=CURVE_STEPS)
                .map(|k| {
                    let t = k as f32 / CURVE_STEPS as f32;
                    on_wall * (1.0 - t) * (1.0 - t)
                        + control * 2.0 * t * (1.0 - t)
                        + on_stab * t * t
                })
                .collect::<Vec<_>>(),
        );
        inside += control - Vec3::new(dir * 0.04, 0.0, z_sign * 0.04);
    }
    let n = rows.len().max(1) as f32;
    mesh.loft_open(&rows, Inside::Point(inside / n));
}

fn build_fin_boom_root(mesh: &mut MeshBuilder, side: f32, z_sign: f32) {
    const STEPS: usize = 10;
    let centre_x = side * BOOM_X;
    let (fs0, fs1) = if z_sign > 0.0 {
        (398.5_f32, 421.0_f32)
    } else {
        (402.0_f32, 421.0_f32)
    };
    for dir in [-1.0_f32, 1.0] {
        let mut rows = Vec::with_capacity(STEPS + 1);
        let mut inside = Vec3::ZERO;
        for i in 0..=STEPS {
            let s = i as f32 / STEPS as f32;
            let y = fs_to_y(fs0 + (fs1 - fs0) * s);
            let theta_crown = if z_sign > 0.0 { 0.0 } else { PI };
            let z_boom = boom_point(side, y, theta_crown).z;
            let r = 0.022 + 0.012 * (1.0 - (2.0 * s - 1.0).powi(2)).max(0.0);
            let fin_hw = fin_half_width(y, z_boom + z_sign * r).max(0.016);
            let boom_pt = boom_point(side, y, theta_crown + dir * z_sign * 0.42);
            let on_fin = Vec3::new(centre_x + dir * (fin_hw + 0.002), y, z_boom + z_sign * r);
            let control = Vec3::new(centre_x + dir * fin_hw, y, z_boom);
            let on_boom = boom_pt + Vec3::new(dir * 0.002, 0.0, z_sign * 0.002);
            rows.push(
                (0..=CURVE_STEPS)
                    .map(|k| {
                        let t = k as f32 / CURVE_STEPS as f32;
                        on_fin * (1.0 - t) * (1.0 - t)
                            + control * 2.0 * t * (1.0 - t)
                            + on_boom * t * t
                    })
                    .collect::<Vec<_>>(),
            );
            inside += control - Vec3::new(dir * 0.03, 0.0, z_sign * 0.03);
        }
        let n = rows.len().max(1) as f32;
        mesh.loft_open(&rows, Inside::Point(inside / n));
    }
}
