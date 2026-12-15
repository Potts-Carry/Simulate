//! Two independent sectors on the port wall. T.O. 01-75FB-1, fig. 6,
//! locates the governor pair beside the throttles, with separate mixture
//! and shutter slots forward of the automatic/manual selectors. The knob
//! centres come from the two wing views. Travel between the photographed
//! settings and the shape of the hidden mechanism are estimates.

mod oxygen;
mod plate;
mod sector;

use std::f32::consts::TAU;

use glam::Vec3;

use super::{CADMIUM, ENAMEL_BLACK, GRIP_BLACK, KNOB_IVORY, WORN_STEEL, control, turn};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::INSIGNIA_RED;

const AFT: Vec3 = Vec3::new(-0.297, 0.413, 0.165);
const FORE: Vec3 = Vec3::new(-0.297, 0.648, 0.168);
const TRIM: Vec3 = Vec3::new(-0.257, 0.501, 0.074);
const GEAR: Vec3 = Vec3::new(-0.348, 0.392, 0.035);
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

struct Housing {
    shell: MeshBuilder,
    enamel: MeshBuilder,
    plated: MeshBuilder,
    rubber: MeshBuilder,
    ivory: MeshBuilder,
    red: MeshBuilder,
}

impl Housing {
    fn new() -> Self {
        Self {
            shell: MeshBuilder::new(),
            enamel: MeshBuilder::new(),
            plated: MeshBuilder::new(),
            rubber: MeshBuilder::new(),
            ivory: MeshBuilder::new(),
            red: MeshBuilder::new(),
        }
    }

    fn prims(self) -> Vec<P38MeshPrim> {
        let cast = mat([0.097, 0.091, 0.077], 0.47, 0.39);
        [
            ("EngineQuadrant", cast, self.shell),
            ("EngineQuadrant/Guides", CADMIUM, self.plated),
            ("EngineQuadrant/Cladding", ENAMEL_BLACK, self.enamel),
            ("EngineQuadrant/Knobs", GRIP_BLACK, self.rubber),
            ("EngineQuadrant/Indicators", KNOB_IVORY, self.ivory),
            ("FeatherSwitches", INSIGNIA_RED, self.red),
        ]
        .into_iter()
        .map(|(name, material, mesh)| {
            fixed(
                &format!("/P38g/CockpitInterior/{name}"),
                P38PartRole::CabinInterior,
                material,
                mesh,
            )
        })
        .collect()
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut body = Housing::new();
    plate::console(&mut body);
    sector::sectors(&mut body);
    oxygen::indicator(&mut body);
    let mut prims = body.prims();
    prims.extend(sector::levers());
    prims.extend(tab_wheel());
    prims.extend(gear_lever());
    prims
}

fn wheel_point(angle: f32, r: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    TRIM + Vec3::new(0., s * r, c * r)
}

// Three tapered webs with a bright inner bead, a stepped hub and a
// separate hand crank. Estimated 1.5 turns either way, positive nose down.
fn tab_wheel() -> Vec<P38MeshPrim> {
    let joint = [turn("trim_elevator", TRIM, X, -1.5 * TAU, 0.)];
    let mut rim = MeshBuilder::new();
    let mut hub = MeshBuilder::new();
    let mut handle = MeshBuilder::new();
    rim.revolve(
        TRIM,
        X,
        &[
            [-0.009, 0.054],
            [-0.009, 0.060],
            [-0.007, 0.0635],
            [-0.004, 0.0645],
            [0.004, 0.0645],
            [0.007, 0.0635],
            [0.009, 0.061],
            [0.009, 0.056],
            [0.008, 0.054],
            [0.005, 0.052],
            [-0.006, 0.052],
            [-0.009, 0.054],
        ],
        72,
    );
    for i in 0..3 {
        let a = 0.16 + TAU * i as f32 / 3.;
        let radial = (wheel_point(a, 1.) - TRIM).normalize();
        let side = radial.cross(X);
        rim.casting(
            TRIM + radial * 0.031,
            side * 0.005,
            radial * 0.026,
            X * 0.005,
            0.004,
        );
        hub.casting(
            TRIM + radial * 0.031 + X * 0.005,
            side * 0.002,
            radial * 0.023,
            X * 0.0011,
            0.0014,
        );
    }
    hub.revolve(
        TRIM,
        X,
        &[
            [-0.014, 0.009],
            [-0.008, 0.012],
            [0.004, 0.012],
            [0.007, 0.010],
            [0.007, 0.007],
            [0.011, 0.006],
            [0.011, 0.001],
        ],
        32,
    );
    hub.screw(TRIM + X * 0.011, X, 0.004, 0.4);
    hub.revolve(
        TRIM,
        X,
        &[
            [0.008, 0.061],
            [0.0095, 0.060],
            [0.0095, 0.056],
            [0.008, 0.055],
        ],
        72,
    );
    let end = wheel_point(2.254, 0.058);
    rim.revolve(
        end,
        X,
        &[
            [0., 0.007],
            [0.010, 0.009],
            [0.014, 0.008],
            [0.016, 0.005],
            [0.036, 0.005],
        ],
        20,
    );
    handle.revolve(
        end,
        X,
        &[
            [0.014, 0.006],
            [0.016, 0.008],
            [0.021, 0.007],
            [0.025, 0.007],
            [0.033, 0.009],
            [0.038, 0.008],
            [0.040, 0.005],
            [0.040, 0.001],
        ],
        24,
    );
    rim.screw(end + X * 0.040, X, 0.0038, 0.);
    let path = "/P38g/CockpitInterior/ElevatorTabWheel";
    vec![
        control(path, WORN_STEEL, rim, &joint),
        control(&format!("{path}/Hub"), CADMIUM, hub, &joint),
        control(&format!("{path}/Handle"), GRIP_BLACK, handle, &joint),
    ]
}

// The handle leaves a slot in the aft face, below the governors.
fn gear_lever() -> Vec<P38MeshPrim> {
    let joint = [turn("gear_lever", GEAR, X, 1.18, 1.)];
    let tip = GEAR + Vec3::new(0., -0.109, -0.085);
    let radial = (tip - GEAR).normalize();
    let mut lever = MeshBuilder::new();
    lever.casting(
        GEAR.lerp(tip, 0.5),
        radial * 0.083,
        X.cross(radial) * 0.007,
        X * 0.0025,
        0.004,
    );
    lever.tube(GEAR - X * 0.006, GEAR + X * 0.006, 0.014, 0.014, 24);
    lever.screw(GEAR + X * 0.006, X, 0.005, 1.15);
    lever.revolve(
        tip,
        -radial,
        &[
            [0.005, 0.005],
            [0.011, 0.009],
            [0.016, 0.009],
            [0.018, 0.006],
        ],
        20,
    );
    let mut knob = MeshBuilder::new();
    knob.ellipsoid(tip, Vec3::splat(0.013), 24, 14);
    let path = "/P38g/CockpitInterior/GearLever";
    vec![
        control(path, CADMIUM, lever, &joint),
        control(&format!("{path}/Knob"), GRIP_BLACK, knob, &joint),
    ]
}
