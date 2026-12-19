//! Glycol radiator scoops on both sides of each tail boom, with rounded intake lips,
//! boundary-layer splitter plates, recessed radiator core grilles, aft discharge ducts,
//! and two-tone articulated coolant exit flaps with hinges and actuators (`AN 01-75F-2`:
//! `FS 265..314`, `0.5..21.5 in` above FRL, exit flaps from `FS 298`).

use std::f32::consts::FRAC_PI_2;

use glam::{DMat4, DVec3, Vec3};

use crate::drawing::{INCH_M, frl_to_z, fs_to_y};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, part};
use crate::stations::{
    BOOM_X, CHROME_OLEO, GUNMETAL, NEUTRAL_GRAY, OLIVE_DRAB, PANEL_BLACK, WHEEL_WELL_ZINC,
    interpolate_boom,
};

/// Outer face of a scoop: `(FS, inches off the boom centreline)`, from the plan view.
const SCOOP_PLAN: [(f32, f32); 7] = [
    (265.0, 17.8),
    (270.0, 19.0),
    (280.0, 19.6),
    (290.0, 19.2),
    (300.0, 17.0),
    (308.0, 14.6),
    (314.0, 11.8),
];
/// Scoop top and bottom above the fuselage reference line (side view).
const SCOOP_TOP_IN: f32 = 21.5;
const SCOOP_BOTTOM_IN: f32 = 0.5;
/// Radius of the scoop's outer corners.
const CORNER_IN: f32 = 3.0;
/// Exit flap hinge station and length (the inner rectangle on the side view).
const FLAP_HINGE_FS: f32 = 298.0;
const FLAP_LENGTH_IN: f32 = 16.0;

pub(crate) fn radiator_prims() -> Vec<P38MeshPrim> {
    let mut olive = MeshBuilder::new();
    let mut gray = MeshBuilder::new();
    let mut cores = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    for side in [-1.0_f32, 1.0] {
        for face in [-1.0_f32, 1.0] {
            build_scoop(
                side * BOOM_X,
                face,
                [&mut olive, &mut gray, &mut cores, &mut hardware],
            );
        }
    }
    let mut prims = vec![
        fixed(
            "/P38g/Powerplant/RadiatorScoops",
            P38PartRole::CabinExterior,
            OLIVE_DRAB,
            olive,
        ),
        fixed(
            "/P38g/Powerplant/RadiatorScoopsUnderside",
            P38PartRole::CabinExterior,
            NEUTRAL_GRAY,
            gray,
        ),
        fixed(
            "/P38g/Powerplant/RadiatorCores",
            P38PartRole::CabinExterior,
            PANEL_BLACK,
            cores,
        ),
        fixed(
            "/P38g/Powerplant/RadiatorHardware",
            P38PartRole::CabinExterior,
            GUNMETAL,
            hardware,
        ),
    ];
    build_exit_flaps(&mut prims);
    prims
}

/// Outer-face offset at `fs`, inches off the boom centreline.
fn outer_in(fs: f32) -> f32 {
    let Some(&first) = SCOOP_PLAN.first() else {
        return 0.0;
    };
    let mut prev = first;
    for &(f, o) in &SCOOP_PLAN {
        if fs <= f {
            let t = ((fs - prev.0) / (f - prev.0).max(1e-3)).clamp(0.0, 1.0);
            return prev.1 + (o - prev.1) * t;
        }
        prev = (f, o);
    }
    prev.1
}

/// One scoop section at `fs` on face `face` (`-1` towards `-x`, `+1` towards `+x`) of the
/// boom at `bx`: the upper half (olive) and lower half (gray), each from the boom to the
/// outer face's mid-height.
fn section(bx: f32, face: f32, fs: f32, inset_in: f32) -> (Vec<Vec3>, Vec<Vec3>) {
    let y = fs_to_y(fs);
    let core = interpolate_boom(y).1 / INCH_M;
    let outer = (outer_in(fs) - inset_in).max(core + 0.5);
    let top = SCOOP_TOP_IN - inset_in;
    let bot = SCOOP_BOTTOM_IN + inset_in;
    let r = (CORNER_IN - 0.5 * inset_in)
        .max(0.6)
        .min(0.5 * (outer - 0.7 * core));
    let at = |off: f32, h: f32| Vec3::new(bx + face * off * INCH_M, y, frl_to_z(h));
    let mid = 0.5 * (top + bot);
    let arc = |h_centre: f32, from: f32| -> Vec<Vec3> {
        (0..=5)
            .map(|i| {
                let a = from + FRAC_PI_2 * (i as f32 / 5.0);
                at(outer - r + r * a.cos(), h_centre + r * a.sin())
            })
            .collect()
    };
    let mut upper = vec![at(0.7 * core, top)];
    upper.extend(arc(top - r, 0.0).into_iter().rev());
    upper.push(at(outer, mid));
    let mut lower = vec![at(outer, mid)];
    lower.extend(arc(bot + r, -FRAC_PI_2).into_iter().rev());
    lower.push(at(0.7 * core, bot));
    (upper, lower)
}

fn build_scoop(bx: f32, face: f32, [olive, gray, cores, hardware]: [&mut MeshBuilder; 4]) {
    let stations: Vec<f32> = SCOOP_PLAN.iter().map(|&(fs, _)| fs).collect();
    let (upper, lower): (Vec<Vec<Vec3>>, Vec<Vec<Vec3>>) = stations
        .iter()
        .map(|&fs| section(bx, face, fs, 0.0))
        .unzip();
    let axis = Vec3::new(bx, fs_to_y(290.0), frl_to_z(10.0));
    olive.loft_open(&upper, Inside::Point(axis));
    gray.loft_open(&lower, Inside::Point(axis));

    // Rounded inward intake lip return from FS 265.0 into the recessed radiator core at FS 267.5.
    let (lip_up, lip_lo): (Vec<Vec<Vec3>>, Vec<Vec<Vec3>>) = [
        (265.0_f32, 0.0_f32),
        (265.2, 0.45),
        (265.9, 0.75),
        (267.6, 0.85),
    ]
    .into_iter()
    .map(|(fs, inset)| section(bx, face, fs, inset))
    .unzip();
    let outside_axis = Vec3::new(bx + face * 4.0, fs_to_y(266.0), frl_to_z(11.0));
    olive.loft_open(&lip_up, Inside::Point(outside_axis));
    gray.loft_open(&lip_lo, Inside::Point(outside_axis));

    // Recessed dark radiator core matrix face at FS 267.5.
    let (up, lo) = section(bx, face, 267.5, 0.85);
    let face_ring: Vec<Vec3> = up.into_iter().chain(lo.into_iter().skip(1)).collect();
    cores.polygon(&face_ring, Vec3::Y);
    build_scoop_grille_and_duct(bx, face, cores, hardware);
}

fn build_scoop_grille_and_duct(
    bx: f32,
    face: f32,
    cores: &mut MeshBuilder,
    hardware: &mut MeshBuilder,
) {
    // Boundary-layer splitter vane and radiator core stiffening grille bars.
    let y_in = fs_to_y(266.4);
    let core_in = interpolate_boom(y_in).1 / INCH_M;
    let out_in = outer_in(266.4) - 1.1;
    let mid_x = bx + face * 0.5 * (core_in + 1.0 + out_in) * INCH_M;
    let half_w = 0.5 * (out_in - (core_in + 1.0)).max(1.0) * INCH_M;
    hardware.slab(
        Vec3::new(
            bx + face * (core_in + 0.55) * INCH_M,
            fs_to_y(266.8),
            frl_to_z(11.0),
        ),
        Vec3::X * 0.004,
        Vec3::Y * 0.036,
        Vec3::Z * (0.40 * (SCOOP_TOP_IN - SCOOP_BOTTOM_IN) * INCH_M),
    );
    for h_in in [4.5_f32, 8.8, 13.2, 17.5] {
        hardware.slab(
            Vec3::new(mid_x, y_in - 0.018, frl_to_z(h_in)),
            Vec3::X * half_w,
            Vec3::Y * 0.006,
            Vec3::Z * 0.003,
        );
    }
    hardware.slab(
        Vec3::new(mid_x, y_in - 0.018, frl_to_z(11.0)),
        Vec3::X * 0.0035,
        Vec3::Y * 0.006,
        Vec3::Z * (0.40 * (SCOOP_TOP_IN - SCOOP_BOTTOM_IN) * INCH_M),
    );
    // Dark recessed aft exit duct face tapered inside the scoop wall behind FS 298..313.
    let duct_half_z = 0.36 * (SCOOP_TOP_IN - SCOOP_BOTTOM_IN) * INCH_M;
    let duct_mid_z = frl_to_z(11.0);
    let duct_rows: Vec<Vec<Vec3>> = [298.8_f32, 312.5]
        .into_iter()
        .map(|fs| {
            let x = bx + face * (outer_in(fs) - 0.85) * INCH_M;
            let y = fs_to_y(fs);
            vec![
                Vec3::new(x, y, duct_mid_z - duct_half_z),
                Vec3::new(x, y, duct_mid_z + duct_half_z),
            ]
        })
        .collect();
    cores.loft_open(
        &duct_rows,
        Inside::Point(Vec3::new(bx - face * 4.0, fs_to_y(306.0), duct_mid_z)),
    );
    let y_hinge = fs_to_y(FLAP_HINGE_FS);
    let x_hinge = bx + face * (outer_in(FLAP_HINGE_FS) - 0.55) * INCH_M;
    for dz in [-0.14_f32, 0.0, 0.14] {
        hardware.slab(
            Vec3::new(x_hinge, y_hinge, duct_mid_z + dz),
            Vec3::X * 0.009,
            Vec3::Y * 0.012,
            Vec3::Z * 0.009,
        );
    }
}

fn build_exit_flaps(prims: &mut Vec<P38MeshPrim>) {
    let mid = 0.5 * (SCOOP_TOP_IN + SCOOP_BOTTOM_IN);
    let half_height = 0.5 * (SCOOP_TOP_IN - SCOOP_BOTTOM_IN - 2.0 * CORNER_IN) * INCH_M;
    let len = FLAP_LENGTH_IN * INCH_M;
    let hinge_out = outer_in(FLAP_HINGE_FS);
    let toe = (hinge_out - outer_in(FLAP_HINGE_FS + FLAP_LENGTH_IN)).atan2(FLAP_LENGTH_IN);

    for (label, side) in [("Left", -1.0_f32), ("Right", 1.0_f32)] {
        let bx = side * BOOM_X;
        for (sub, face) in [("In", -1.0_f32), ("Out", 1.0_f32)] {
            let rest = DMat4::from_translation(DVec3::new(
                f64::from(bx + face * hinge_out * INCH_M),
                f64::from(fs_to_y(FLAP_HINGE_FS)),
                f64::from(frl_to_z(mid)),
            )) * DMat4::from_rotation_z(f64::from(-face * toe));
            let base = format!("/P38g/Cooling/CoolantFlap{label}{sub}");
            build_single_exit_flap(prims, &base, face, rest, len, half_height);
        }
    }
}

fn build_single_exit_flap(
    prims: &mut Vec<P38MeshPrim>,
    base: &str,
    face: f32,
    rest: DMat4,
    len: f32,
    half_height: f32,
) {
    let hinge_axis = Some(DVec3::new(0.0, 0.0, f64::from(face)));
    // Bevelled two-tone exterior flap panels: olive above the midline, gray below.
    for (suffix, mat, z0, z1) in [
        ("", OLIVE_DRAB, 0.0_f32, half_height),
        ("Underside", NEUTRAL_GRAY, -half_height, 0.0_f32),
    ] {
        let mut panel = MeshBuilder::new();
        let rows: Vec<Vec<Vec3>> = [
            (0.0_f32, 0.008_f32),
            (-0.04, 0.009),
            (-len + 0.025, 0.007),
            (-len, 0.003),
        ]
        .into_iter()
        .map(|(y, tx)| vec![Vec3::new(face * tx, y, z0), Vec3::new(face * tx, y, z1)])
        .collect();
        panel.loft_open(
            &rows,
            Inside::Point(Vec3::new(-face * 10.0, -0.5 * len, 0.5 * (z0 + z1))),
        );
        panel.slab(
            Vec3::new(face * 0.002, -0.5 * len, 0.5 * (z0 + z1)),
            Vec3::X * 0.003,
            Vec3::Y * (0.5 * len),
            Vec3::Z * (0.5 * (z1 - z0)),
        );
        let mut prim = part(
            &format!("{base}{suffix}"),
            P38PartRole::CabinExterior,
            mat,
            rest,
            panel,
        );
        prim.custom_hinge_axis = hinge_axis;
        prims.push(prim);
    }

    // Inner zinc-chromate liner & stiffening ribs on the discharge face of the flap.
    add_exit_flap_liner_and_actuator(prims, base, face, rest, len, half_height, hinge_axis);
}

fn add_exit_flap_liner_and_actuator(
    prims: &mut Vec<P38MeshPrim>,
    base: &str,
    face: f32,
    rest: DMat4,
    len: f32,
    half_height: f32,
    hinge_axis: Option<DVec3>,
) {
    let mut liner = MeshBuilder::new();
    liner.slab(
        Vec3::new(-face * 0.004, -0.5 * len, 0.0),
        Vec3::X * 0.003,
        Vec3::Y * (0.48 * len),
        Vec3::Z * (0.96 * half_height),
    );
    for dz in [-0.14_f32, 0.0, 0.14] {
        liner.tube(
            Vec3::new(-face * 0.006, -0.004, dz - 0.014),
            Vec3::new(-face * 0.006, -0.004, dz + 0.014),
            0.0055,
            0.0055,
            10,
        );
        liner.slab(
            Vec3::new(-face * 0.009, -0.45 * len, dz),
            Vec3::X * 0.004,
            Vec3::Y * (0.42 * len),
            Vec3::Z * 0.006,
        );
    }
    let mut liner_prim = part(
        &format!("{base}Liner"),
        P38PartRole::CabinExterior,
        WHEEL_WELL_ZINC,
        rest,
        liner,
    );
    liner_prim.custom_hinge_axis = hinge_axis;
    prims.push(liner_prim);

    let mut act = MeshBuilder::new();
    let clevis = Vec3::new(-face * 0.010, -0.14, 0.0);
    let rod_end = Vec3::new(-face * 0.078, -0.05, 0.0);
    act.tube(clevis, rod_end, 0.0055, 0.0055, 10);
    act.slab(clevis, Vec3::X * 0.008, Vec3::Y * 0.012, Vec3::Z * 0.014);
    let mut act_prim = part(
        &format!("{base}Actuator"),
        P38PartRole::CabinExterior,
        CHROME_OLEO,
        rest,
        act,
    );
    act_prim.custom_hinge_axis = hinge_axis;
    prims.push(act_prim);
}
