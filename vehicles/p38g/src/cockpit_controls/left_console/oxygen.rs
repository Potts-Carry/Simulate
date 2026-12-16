//! Demand installation, T.O. 01-75F-1 Fig. 27. The rolled
//! edge and four corners place the face in the right wing photograph.
//! T.O. 01-75FB-1 figs. 25 and 27 distinguish the constant-flow
//! regulator knob from this installation with its separate regulator.
//! The inclination and concealed return to the console are estimates.
//! The single pressure scale carries no simulated indication.

use glam::Quat;

use super::{
    ENAMEL_BLACK, GRIP_BLACK, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, WORN_STEEL, X, Y, Z,
    fixed, mat,
};
use crate::cockpit_controls::OXYGEN_STUD as PITCH;
use crate::instrument_panel::COVER_GLASS;
use crate::mesh::plate::punched_plate;

pub(super) const CENTRE: Vec3 = Vec3::new(-0.26165, 0.389, -0.0309);
const R: f32 = 0.02477;
const BORE: f32 = 0.02485;
const FACE: f32 = 0.001;

pub(super) fn orientation() -> Quat {
    Quat::from_rotation_x(-54_f32.to_radians())
}

pub(super) fn indicator() -> Vec<P38MeshPrim> {
    let orientation = orientation();
    let v = orientation * Z;
    let n = orientation * (-Y);
    let mut casing = MeshBuilder::new();
    let mut silver = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    casing.revolve(
        CENTRE,
        n,
        &[
            [-0.057, 0.],
            [-0.057, 0.023],
            [-0.056, 0.0255],
            [-0.053, 0.0274],
            [-0.008, 0.028],
            [-0.002, 0.0285],
            [0., 0.0285],
            [0., 0.0245],
            [-0.001, 0.0245],
            [-0.001, 0.],
        ],
        56,
    );
    housing(&mut casing, &mut silver, v, n);
    fasteners(&mut hardware, &mut silver, v, n);
    piping(&mut casing, &mut silver, v, n);
    let mut glass = MeshBuilder::new();
    glass.revolve(
        CENTRE,
        n,
        &[
            [0.00396, 0.],
            [0.00396, 0.0246],
            [0.00396, 0.02493],
            [0.00486, 0.02493],
            [0.00486, 0.0246],
            [0.00486, 0.],
        ],
        72,
    );
    let crystal = fixed(
        "/P38g/CockpitInterior/Oxygen/CoverGlass",
        P38PartRole::CabinGlass,
        COVER_GLASS,
        glass,
    );
    let mut dial = MeshBuilder::new();
    dial.tube(CENTRE - n * 0.00015, CENTRE + n * FACE, R, R, 80);
    let prefix = "/P38g/CockpitInterior/Oxygen";
    let case = |name: &str, material, mesh| {
        fixed(
            &format!("{prefix}{name}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        )
    };
    vec![
        case("", mat([0.011, 0.011, 0.010], 0.21, 0.54), casing),
        case("/Rim", WORN_STEEL, silver),
        case("/Fasteners", GRIP_BLACK, hardware),
        case("/Flange", ENAMEL_BLACK, flange(orientation, n)),
        case(
            "/Mount",
            mat([0.115, 0.109, 0.093], 0.54, 0.37),
            mount(orientation, n),
        ),
        case("/Index", mat([0.74, 0.584, 0.278], 0., 0.54), pointer(v, n)),
        crystal,
        fixed(
            &format!("{prefix}/oxygen_pressure/empty"),
            P38PartRole::DisplaySurface,
            mat([0.022, 0.022, 0.019], 0.07, 0.53),
            dial,
        )
        .printed(CENTRE, X, v, R),
    ]
}

fn mount(orientation: Quat, n: Vec3) -> MeshBuilder {
    // The open return under the gauge, visible in Fig. 27, distinguishes
    // this bracket from the stand with a valve directly below the scale.
    let outline = [
        [-0.033, 0.036],
        [0.033, 0.036],
        [0.037, 0.034],
        [0.038, 0.030],
        [0.038, -0.045],
        [0.001, -0.045],
        [0.001, -0.040],
        [-0.001, -0.035],
        [-0.005, -0.032],
        [-0.013, -0.031],
        [-0.019, -0.033],
        [-0.023, -0.036],
        [-0.024, -0.041],
        [-0.024, -0.045],
        [-0.038, -0.045],
        [-0.038, 0.030],
        [-0.037, 0.034],
    ];
    punched_plate(&outline, 0.001, &openings(0.0287)).placed(CENTRE - n * 0.00061, orientation)
}

fn openings(bore: f32) -> [([f32; 2], f32); 5] {
    [
        ([0., 0.], bore),
        ([PITCH, PITCH], 0.00238125),
        ([-PITCH, PITCH], 0.00238125),
        ([PITCH, -PITCH], 0.00238125),
        ([-PITCH, -PITCH], 0.00238125),
    ]
}

fn flange(orientation: Quat, n: Vec3) -> MeshBuilder {
    let mut outline = Vec::new();
    for (x, h, start) in [(1., 1., 0.), (1., -1., 1.), (-1., -1., 2.), (-1., 1., 3.)] {
        for j in 0..=6 {
            let (s, c) = ((start + j as f32 / 6.) * std::f32::consts::FRAC_PI_2).sin_cos();
            outline.push([x * 0.0248 + s * 0.0051, h * 0.0248 + c * 0.0051]);
        }
    }
    punched_plate(&outline, 0.0011, &openings(BORE)).placed(CENTRE + n * 0.00149, orientation)
}

// The zero index and black counterweight line up across the hub in
// 061019-F-1234P-003. Leave this a static part of the parked instrument.
fn pointer(v: Vec3, n: Vec3) -> MeshBuilder {
    let points = [
        [-0.0203, 0.],
        [-0.01495, 0.00294],
        [-0.01385, 0.00155],
        [-0.0017, 0.00149],
        [-0.0017, -0.00149],
        [-0.01385, -0.00155],
        [-0.01495, -0.00294],
    ];
    let q = Quat::from_mat3(&glam::Mat3::from_cols(X, -n, v));
    punched_plate(&points, 0.00025, &[]).placed(CENTRE + n * 0.00204, q)
}

fn housing(case: &mut MeshBuilder, metal: &mut MeshBuilder, v: Vec3, n: Vec3) {
    case.revolve(
        CENTRE,
        n,
        &[
            [0.0025, 0.0289],
            [0.0038, 0.02895],
            [0.005, 0.02854],
            [0.0056, 0.02775],
            [0.0056, 0.0267],
            [0.0046, 0.0254],
            [0.0022, BORE],
            [0.0022, 0.02855],
            [0.0025, 0.0289],
        ],
        72,
    );
    metal.revolve(
        CENTRE,
        n,
        &[
            [0.0025, 0.0263],
            [0.0057, 0.0261],
            [0.0059, 0.0256],
            [0.0056, 0.025],
            [0.0043, BORE],
            [0.0025, BORE],
            [0.0025, 0.0263],
        ],
        72,
    );
    for sign in [-1., 1.] {
        let cheek = CENTRE + X * (0.0378 * sign) - v * 0.006;
        case.casting(
            cheek - n * 0.017 - X * sign * 0.00185,
            n * 0.016,
            v * 0.039,
            X * 0.001,
            0.002,
        );
        metal.casting(
            cheek - n * 0.002,
            n * 0.0048,
            v * 0.039,
            X * 0.00122,
            0.0018,
        );
    }
    let lip = CENTRE + v * 0.0358;
    metal.folded_channel(&[-0.0369, 0.0369].map(|x| {
        let wall = lip + X * x;
        [
            (0.0005, -0.001),
            (0.0005, 0.001),
            (-0.040, 0.001),
            (-0.043, 0.),
            (-0.044, -0.003),
            (-0.044, -0.007),
            (-0.042, -0.007),
            (-0.042, -0.003),
            (-0.040, -0.001),
        ]
        .map(|(a, b)| wall + n * a + v * b)
        .to_vec()
    }));
}

fn fasteners(black: &mut MeshBuilder, metal: &mut MeshBuilder, v: Vec3, n: Vec3) {
    for x in [-1., 1.] {
        for z in [-PITCH, PITCH] {
            let p = CENTRE + X * (PITCH * x) + v * z + n * 0.00259;
            black.tube(p - n * 0.007, p + n * 0.0004, 0.00198, 0.00198, 20);
            black.tube(p, p + n * 0.0008, 0.0037, 0.00352, 24);
            metal.screw(p + n * 0.0008, n, 0.0029, x * 0.82 + z * 9.);
        }
        let base = CENTRE + X * (x * 0.010) - v * 0.008 + n * FACE;
        black.tube(base, base + n * 0.00055, 0.0014, 0.00115, 10);
    }
    let tail = CENTRE + n * 0.00204;
    black.slab(tail + X * 0.005, X * 0.005, v * 0.00063, n * 0.00024);
    black.tube(
        tail + X * 0.0094 - n * 0.00025,
        tail + X * 0.0094 + n * 0.00025,
        0.00198,
        0.00194,
        20,
    );
    black.tube(CENTRE, CENTRE + n * 0.0026, 0.00255, 0.0023, 16);
    metal.tube(CENTRE + n * 0.0026, CENTRE + n * 0.0030, 0.0011, 0.001, 10);
}

fn piping(case: &mut MeshBuilder, metal: &mut MeshBuilder, v: Vec3, n: Vec3) {
    let post = CENTRE - n * 0.024 - X * 0.04035;
    metal.casting(post, X * 0.0057, v * 0.035, n * 0.022, 0.004);
    let base = CENTRE - n * 0.057;
    case.tube(base, base - n * 0.009, 0.012, 0.009, 24);
    metal.tube(base - n * 0.008, base - n * 0.017, 0.009, 0.009, 6);
}
