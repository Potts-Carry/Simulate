//! Rear-view mirror on the opening roof. The general arrangement
//! supplies the side limits and the width partway up the fairing.
//! A clear blister is inferred from F-5 photographs (a later proxy).
//! <https://33rdprs.sethpyle.com/html/aircraft/P38intro.html>
//! The rolled seat, mounting lugs and curvature are estimates.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{DMat4, DVec3, Vec3};

use super::{hatch_hinge, pane_joint};
use crate::drawing::{
    INCH_M, MIRROR_FAIRING_APEX_ABOVE_FRL_IN, MIRROR_FAIRING_FS_IN, MIRROR_FAIRING_WIDTH_IN,
    frl_to_z, fs_to_y,
};
use crate::gondola::canopy_point;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, mat, part};
use crate::stations::CANOPY_GLASS;

const SLICES: usize = 40;

struct Shell {
    root: Vec3,
    height: f32,
    length: f32,
    half: f32,
}

impl Shell {
    fn new() -> Self {
        let (fwd, aft) = MIRROR_FAIRING_FS_IN;
        let heel = canopy_point(fs_to_y(aft), 0.);
        Self {
            root: heel - hatch_hinge(),
            height: frl_to_z(MIRROR_FAIRING_APEX_ABOVE_FRL_IN) - heel.z,
            length: fs_to_y(fwd) - heel.y,
            half: 0.5 * MIRROR_FAIRING_WIDTH_IN * INCH_M / 0.89,
        }
    }

    fn at(&self, t: f32, angle: f32) -> Vec3 {
        let (sin, cos) = angle.sin_cos();
        let width = self.half * (t * (2. - t)).sqrt();
        let x = sin * width;
        let rise = self.height * (1. - (1. - t).powf(1.68));
        // Match the transverse camber where the skirt bears on the roof.
        let z = cos * rise - 1.95 * x * x;
        self.root + Vec3::new(x, self.length * (1. - t), z)
    }

    fn shroud(&self) -> MeshBuilder {
        let mut pane = MeshBuilder::new();
        let mut rows = Vec::new();
        for i in 0..=28 {
            let t = i as f32 / 28.;
            rows.push(
                (0..=SLICES)
                    .map(|j| self.at(t, PI * j as f32 / SLICES as f32 - FRAC_PI_2))
                    .collect(),
            );
        }
        pane.loft_open(
            &rows,
            Inside::Point(self.root + Vec3::Y * 0.026 + Vec3::Z * 0.029),
        );
        if let Some(end) = rows.last() {
            pane.polygon(end, Vec3::NEG_Y);
        }
        pane
    }

    fn bedding(&self, mesh: &mut MeshBuilder) {
        let mut loop_edge = Vec::new();
        for i in -48i32..=48 {
            let t = (i as f32 / 48.).abs().powi(2);
            let p = self.at(t, if i < 0 { -FRAC_PI_2 } else { FRAC_PI_2 });
            loop_edge.push(p);
        }
        for i in 1..=28 {
            let x = self.half * (1. - i as f32 / 14.);
            loop_edge.push(self.root + Vec3::new(x, 0., -1.95 * x * x));
        }
        mesh.conduit(&loop_edge, 0.0039, 10);
        for (i, &p) in loop_edge.iter().enumerate().skip(4).step_by(9) {
            mesh.screw(p + Vec3::Z * 0.0034, Vec3::Z, 0.0024, i as f32 * 1.27);
        }
    }
}

fn head(root: Vec3, body: &mut MeshBuilder, reflector: &mut MeshBuilder) {
    let centre = root + Vec3::new(0., 0.022, 0.051);
    let out = Vec3::new(0., -1., -0.19).normalize();
    let up = out.cross(Vec3::X);
    let ring = |w: f32, h: f32, d: f32| {
        (0..SLICES)
            .map(|i| {
                let (s, c) = (TAU * i as f32 / SLICES as f32).sin_cos();
                centre + out * d + Vec3::X * w * c + up * h * s
            })
            .collect::<Vec<_>>()
    };
    let rear = [
        ring(0.027, 0.015, -0.012),
        ring(0.046, 0.030, -0.007),
        ring(0.051, 0.034, -0.004),
        ring(0.051, 0.034, 0.001),
        ring(0.049, 0.032, 0.0025),
    ];
    body.loft(&rear, true, Inside::Axis);
    let surface = [
        ring(0.047, 0.030, 0.0026),
        ring(0.044, 0.028, 0.0031),
        ring(0.035, 0.022, 0.0038),
        ring(0.021, 0.013, 0.0044),
        ring(0.006, 0.0038, 0.00475),
    ];
    reflector.loft(&surface, true, Inside::Axis);
    let pivot = centre - out * 0.013;
    body.ellipsoid(pivot, Vec3::splat(0.0105), 28, 14);
    let foot = root + Vec3::Y * 0.066;
    body.tube(
        foot - Vec3::Z * 0.001,
        foot + Vec3::Z * 0.005,
        0.022,
        0.019,
        32,
    );
    body.tube(foot, pivot, 0.007, 0.006, 20);
    for sign in [-1., 1.] {
        body.screw(
            foot + Vec3::new(0.013 * sign, 0., 0.005),
            Vec3::Z,
            0.003,
            1.1 * sign,
        );
    }
}

pub(super) fn prims() -> [P38MeshPrim; 3] {
    let shell = Shell::new();
    let mut frame = MeshBuilder::new();
    let mut face = MeshBuilder::new();
    shell.bedding(&mut frame);
    head(shell.root, &mut frame, &mut face);
    let mount = |suffix: &str, role, material, mesh| {
        let mut prim = part(
            &format!("/P38g/Canopy/MirrorFairing{suffix}"),
            role,
            material,
            DMat4::from_translation(hatch_hinge().as_dvec3()),
            mesh,
        );
        prim.custom_hinge_axis = Some(DVec3::X);
        prim.control_joints = pane_joint("Hatch").into_iter().collect();
        prim
    };
    let metal = P38PartRole::CabinExterior;
    let mut pane = mount("", P38PartRole::CabinGlass, CANOPY_GLASS, shell.shroud());
    pane.double_sided = true;
    [
        pane,
        mount(
            "/Mount",
            metal,
            mat([0.041, 0.044, 0.037], 0.37, 0.38),
            frame,
        ),
        mount(
            "/Reflector",
            metal,
            mat([0.82, 0.85, 0.83], 0.98, 0.061),
            face,
        ),
    ]
}
