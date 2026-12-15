//! Articulated P-38G-13-LO flight controls, Curtiss Electric full-feathering
//! propellers, flaps, ailerons, elevator and rudders (`T.O. 01-75F-1`); the landing gear
//! is built in [`crate::gear`].

use std::f32::consts::TAU;

use glam::{DMat4, DVec3, Vec3};

pub(crate) mod surfaces;
use crate::drawing::INCH_M;
use crate::gear::{build_main_gear, build_nose_gear};
use crate::mesh::{
    Inside, MeshBuilder, P38Material, P38MeshPrim, P38PartRole, circle_segments, part,
};
use crate::stations::{
    BOOM_X, NEUTRAL_GRAY, OLIVE_DRAB, PROP_BLACK, PROP_BLADE_OFFSET_M, PROP_HUB_Y, PROP_HUB_Z,
    PROP_RADIUS_M, PROP_YELLOW,
};

pub(crate) fn articulated_prims() -> Vec<P38MeshPrim> {
    let mut prims = Vec::new();
    build_curtiss_propellers(&mut prims);
    build_propeller_discs(&mut prims);
    surfaces::build(&mut prims);
    build_nose_gear(&mut prims);
    build_main_gear(&mut prims);
    prims
}

/// Fine stop and twist reference used by the Curtiss Electric FCS at 75% radius.
pub const P38_BLADE_REST_DEG: f64 = 16.8;

fn build_curtiss_propellers(prims: &mut Vec<P38MeshPrim>) {
    for (label, side) in [("PropLeft", -1.0_f32), ("PropRight", 1.0_f32)] {
        let hub_rest = DMat4::from_translation(DVec3::new(
            f64::from(side * BOOM_X),
            f64::from(PROP_HUB_Y),
            f64::from(PROP_HUB_Z),
        ));
        // Spinners painted with the airframe, as on the 339th FS's P-38G-13s (photo of
        // 43-2239 at Fighter 2, 1943); the nose is the blunt ogive of the AN 01-75F-2 plan
        // view (26 in base, half-width 11.5 in ten inches aft of the tip).
        for (sub, mat, rings_spec) in [
            (
                "SpinnerBase",
                OLIVE_DRAB,
                &[
                    (0.0_f32, 0.33_f32),
                    (0.085, 0.324),
                    (0.17, 0.311),
                    (0.252, 0.294),
                    (0.256, 0.290),
                    (0.26, 0.285),
                ][..],
            ),
            (
                "SpinnerNose",
                OLIVE_DRAB,
                &[
                    (0.26, 0.285),
                    (0.264, 0.291),
                    (0.32, 0.275),
                    (0.40, 0.245),
                    (0.53, 0.18),
                    (0.64, 0.095),
                    (0.69, 0.045),
                    (0.704, 0.024),
                    (0.71, 0.005),
                ][..],
            ),
        ] {
            let mut m = MeshBuilder::new();
            let rings: Vec<Vec<Vec3>> = rings_spec
                .iter()
                .map(|&(y, r)| circle_xz(y, r, circle_segments(0.33)))
                .collect();
            m.loft(&rings, true, Inside::Axis);
            prims.push(part(
                &format!("/P38g/{label}/{sub}"),
                P38PartRole::PropellerSpinner,
                mat,
                hub_rest,
                m,
            ));
        }
        for b in 0..3_u32 {
            let blade_rest = hub_rest
                * DMat4::from_translation(DVec3::Y * f64::from(PROP_BLADE_OFFSET_M))
                * DMat4::from_rotation_y(f64::from(b) * (std::f64::consts::TAU / 3.0));
            let (body, tip) = build_curtiss_paddle_blade(-side);
            for (sub, mat, mesh) in [("Blade", PROP_BLACK, body), ("BladeTip", PROP_YELLOW, tip)] {
                let mut p = part(
                    &format!("/P38g/{label}/{sub}{b}"),
                    P38PartRole::PropellerBlades,
                    mat,
                    blade_rest,
                    mesh,
                );
                p.custom_hinge_axis = Some(DVec3::X * f64::from(side));
                prims.push(p);
            }
        }
    }
}

fn build_propeller_discs(prims: &mut Vec<P38MeshPrim>) {
    // The blur wears the blades' paint; a blur's emissive colour is its tip paint.
    let disc_mat = P38Material {
        diffuse_rgb: PROP_BLACK.diffuse_rgb,
        emissive_rgb: PROP_YELLOW.diffuse_rgb,
        metallic: 0.15,
        roughness: 0.35,
        opacity: 0.22,
    };
    for (name, side) in [("PropDiscLeft", -1.0_f32), ("PropDiscRight", 1.0_f32)] {
        let mut disc = MeshBuilder::new();
        disc.disc_xz(PROP_RADIUS_M, 128);
        let rest = DMat4::from_translation(DVec3::new(
            f64::from(side * BOOM_X),
            f64::from(PROP_HUB_Y + PROP_BLADE_OFFSET_M),
            f64::from(PROP_HUB_Z),
        ));
        let mut p = part(
            &format!("/P38g/{name}"),
            P38PartRole::PropellerDisc,
            disc_mat,
            rest,
            disc,
        );
        p.double_sided = true;
        prims.push(p);
    }
}

fn circle_xz(y: f32, r: f32, segs: u32) -> Vec<Vec3> {
    (0..segs)
        .map(|i| {
            let (s, c) = (TAU * i as f32 / segs as f32).sin_cos();
            Vec3::new(c * r, y, s * r)
        })
        .collect()
}

/// Blade planform of `design/curtiss_electric_3b.json` (the propeller performance model's
/// own blade): chord over diameter `base + bulge * sin(pi * (x - 0.2) / 0.85)` less a
/// linear `tip_taper` over the outer tenth, and thickness over chord falling linearly
/// from `root` to `tip`, at radius fraction `x`.
pub(crate) const BLADE_CHORD_OVER_D: (f32, f32, f32) = (0.055, 0.030, 0.02);
pub(crate) const BLADE_THICKNESS_OVER_CHORD: (f32, f32) = (0.30, 0.06);

/// Chord and half-thickness of the blade at radius `r_m`, metres.
fn blade_section(r_m: f32) -> (f32, f32) {
    let (base, bulge, taper) = BLADE_CHORD_OVER_D;
    let (root_t, tip_t) = BLADE_THICKNESS_OVER_CHORD;
    let x = (r_m / PROP_RADIUS_M).clamp(0.0, 1.0);
    let planform = base + bulge * (std::f32::consts::PI * ((x - 0.2) / 0.85).min(1.0)).sin();
    let chord = (planform - taper * ((x - 0.9).max(0.0) / 0.1)) * 2.0 * PROP_RADIUS_M;
    let t_over_c = root_t + (tip_t - root_t) * ((x - 0.2) / 0.8).clamp(0.0, 1.0);
    (chord, 0.5 * t_over_c * chord)
}

/// Constant geometric pitch at the design advance ratio in
/// design/curtiss_electric_3b.json, as in propeller_bem.py. Pitch changes
/// rotate this whole twisted section about its radial shaft.
fn blade_twist(x: f32) -> f32 {
    let pitch = 2.3 / std::f32::consts::PI;
    (pitch / x).atan() - (pitch / 0.75).atan()
}

fn build_curtiss_paddle_blade(hand: f32) -> (MeshBuilder, MeshBuilder) {
    let mut body = MeshBuilder::new();
    // The neck emerges from the spinner at the blade plane. Blend the
    // circular shank into the airfoil instead of capping it inside a paddle.
    let ring = |r: f32, scale: f32| {
        let (chord, half_t) = blade_section(r);
        let beta = (P38_BLADE_REST_DEG as f32).to_radians() + blade_twist(r / PROP_RADIUS_M);
        blade_ring(r, chord * scale, half_t * scale, beta, hand)
    };
    let tip_start = PROP_RADIUS_M - 4.0 * INCH_M;
    let mut rings: Vec<_> = [0.21_f32, 0.28, 0.30, 0.32, 0.36, 0.41]
        .map(|r| ring(r, 1.0))
        .into();
    rings.extend((0..=40).map(|i| ring((0.25 + i as f32 / 60.0) * PROP_RADIUS_M, 1.0)));
    rings.push(ring(tip_start, 1.0));
    body.loft(&rings, false, Inside::Axis);
    // USMC 127-GR-8-72001 shows a narrow light band and a blunt outer
    // edge. Four inches is the paint estimate used by the shutter shader.
    let mut tip = MeshBuilder::new();
    let tip_rings: Vec<_> = [
        (tip_start, 1.0),
        (PROP_RADIUS_M - 0.055, 1.0),
        (PROP_RADIUS_M - 0.022, 0.97),
        (PROP_RADIUS_M - 0.009, 0.90),
        (PROP_RADIUS_M - 0.003, 0.80),
        (PROP_RADIUS_M, 0.64),
    ]
    .map(|(r, scale)| ring(r, scale))
    .into();
    tip.loft(&tip_rings, false, Inside::Axis);
    if let Some(end) = tip_rings.last() {
        tip.polygon(end, Vec3::X);
    }
    (body, tip)
}

fn blade_ring(r: f32, chord: f32, half_t: f32, beta: f32, hand: f32) -> Vec<Vec3> {
    let (sb, cb) = beta.sin_cos();
    // At +X the port blade travels upwards and the starboard blade
    // downwards. Both leading edges advance towards +Y.
    let front = Vec3::new(0.0, sb, hand * cb);
    let normal = Vec3::new(0.0, cb, -hand * sb);
    let t = ((r - 0.304) / 0.118).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    (0..48)
        .map(|i| {
            let a = TAU * i as f32 / 48.0;
            let u = 0.5 * (1.0 - a.cos());
            let shape = 10.0
                * (0.2969 * u.sqrt() - 0.126 * u - 0.3516 * u * u + 0.2843 * u.powi(3)
                    - 0.1036 * u.powi(4));
            let section =
                front * ((0.5 - u) * chord) + normal * (shape * half_t * a.sin().signum());
            let shank = (front * a.cos() + normal * a.sin()) * 0.055;
            Vec3::X * r + shank.lerp(section, t)
        })
        .collect()
}

/// A control surface lofted through closed `aerofoil` sections (ordered by increasing
/// `x`), painted like the wing: olive drab on top and on the end ribs, neutral gray
/// underneath. Both halves share the role and rest frame so they deflect together.
pub(crate) fn push_two_tone(
    prims: &mut Vec<P38MeshPrim>,
    path: &str,
    role: P38PartRole,
    rest: DMat4,
    sections: &[Vec<Vec3>],
    hinge_axis: Option<DVec3>,
) {
    // `aerofoil` rings run leading edge (index 0) over the top to the trailing edge
    // (index half) and back underneath.
    let half = sections.first().map_or(0, |r| r.len() / 2);
    let upper_rows: Vec<Vec<Vec3>> = sections
        .iter()
        .map(|r| r.iter().take(half + 1).copied().collect())
        .collect();
    let lower_rows: Vec<Vec<Vec3>> = sections
        .iter()
        .map(|r| {
            r.iter()
                .skip(half)
                .chain(r.iter().take(1))
                .copied()
                .collect()
        })
        .collect();
    let mut upper = MeshBuilder::new();
    upper.loft_open(&upper_rows, Inside::Point(Vec3::new(0.0, 0.0, -10.0)));
    for (ring, outward) in [(sections.first(), Vec3::NEG_X), (sections.last(), Vec3::X)] {
        if let Some(ring) = ring {
            upper.polygon(ring, outward);
        }
    }
    let mut lower = MeshBuilder::new();
    lower.loft_open(&lower_rows, Inside::Point(Vec3::new(0.0, 0.0, 10.0)));
    for (sub, mat, mesh) in [("", OLIVE_DRAB, upper), ("Underside", NEUTRAL_GRAY, lower)] {
        let mut prim = part(&format!("{path}{sub}"), role, mat, rest, mesh);
        prim.custom_hinge_axis = hinge_axis;
        prims.push(prim);
    }
}
