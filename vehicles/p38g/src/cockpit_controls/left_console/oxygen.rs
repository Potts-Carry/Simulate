//! Demand installation, T.O. 01-75F-1 Fig. 27. The rolled
//! edge and four corners place the face in the right wing photograph.
//! The inclination and concealed return to the console are estimates.
//! The single pressure scale carries no simulated indication.

use glam::Quat;

use super::{
    ENAMEL_BLACK, GRIP_BLACK, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, WORN_STEEL, X, Y, Z,
    fixed, mat,
};
use crate::instrument_panel::COVER_GLASS;
use crate::mesh::{fair_curve, plate::punched_plate};

const CENTRE: Vec3 = Vec3::new(-0.263, 0.386, -0.028);
const R: f32 = 0.025;
const BORE: f32 = 0.02485;

pub(super) fn indicator() -> Vec<P38MeshPrim> {
    let orientation = Quat::from_rotation_x(-55_f32.to_radians());
    let v = orientation * Z;
    let n = orientation * (-Y);
    let mut casing = MeshBuilder::new();
    let mut silver = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    casing.tube(CENTRE - n * 0.057, CENTRE - n * 0.00025, 0.026, 0.029, 64);
    housing(&mut casing, &mut silver, v, n);
    fasteners(&mut hardware, &mut silver, v, n);
    piping(&mut casing, &mut silver, v, n);
    let mut glass = MeshBuilder::new();
    glass.disc_xz(BORE, 64);
    let mut crystal = fixed(
        "/P38g/CockpitInterior/Oxygen/CoverGlass",
        P38PartRole::CabinGlass,
        COVER_GLASS,
        glass.placed(CENTRE + n * 0.0047, orientation),
    );
    crystal.double_sided = true;
    let mut dial = MeshBuilder::new();
    dial.label_quad(CENTRE, X * R, v * R);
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
        case("", ENAMEL_BLACK, casing),
        case("/Rim", WORN_STEEL, silver),
        case("/Fasteners", GRIP_BLACK, hardware),
        case("/Flange", ENAMEL_BLACK, flange(orientation, n)),
        case(
            "/Mount",
            mat([0.115, 0.109, 0.093], 0.54, 0.37),
            mount(orientation, n),
        ),
        crystal,
        fixed(
            &format!("{prefix}/oxygen_pressure/empty"),
            P38PartRole::DisplaySurface,
            mat([0.022, 0.022, 0.019], 0.07, 0.53),
            dial,
        ),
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
    punched_plate(&outline, 0.001, &[([0., 0.], 0.029)]).placed(CENTRE - n * 0.00061, orientation)
}

fn flange(orientation: Quat, n: Vec3) -> MeshBuilder {
    let outline = [
        [-0.028, 0.0327],
        [0.028, 0.0327],
        [0.0315, 0.031],
        [0.0328, 0.028],
        [0.0328, -0.028],
        [0.0315, -0.0315],
        [0.028, -0.0327],
        [-0.028, -0.0327],
        [-0.0315, -0.0315],
        [-0.0328, -0.028],
        [-0.0328, 0.028],
        [-0.0315, 0.031],
    ];
    punched_plate(&outline, 0.0011, &[([0., 0.], BORE)]).placed(CENTRE + n * 0.00155, orientation)
}

fn housing(case: &mut MeshBuilder, metal: &mut MeshBuilder, v: Vec3, n: Vec3) {
    case.revolve(
        CENTRE,
        n,
        &[
            [0.0026, 0.0314],
            [0.0038, 0.0314],
            [0.005, 0.0307],
            [0.0056, 0.029],
            [0.0056, 0.0267],
            [0.0046, 0.0254],
            [0.0022, BORE],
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
        ],
        72,
    );
    for sign in [-1., 1.] {
        let cheek = CENTRE + X * (0.0378 * sign) - v * 0.006;
        metal.casting(cheek - n * 0.020, n * 0.023, v * 0.039, X * 0.0011, 0.002);
    }
    metal.casting(
        CENTRE + v * 0.0358 - n * 0.021,
        X * 0.035,
        v * 0.001,
        n * 0.0215,
        0.0018,
    );
}

fn fasteners(black: &mut MeshBuilder, metal: &mut MeshBuilder, v: Vec3, n: Vec3) {
    for x in [-1., 1.] {
        for z in [-0.027, 0.027] {
            let p = CENTRE + X * (0.027 * x) + v * z + n * 0.00265;
            black.tube(p, p + n * 0.0008, 0.0042, 0.004, 24);
            metal.screw(p + n * 0.0008, n, 0.0029, x * 0.82 + z * 9.);
        }
        black.screw(CENTRE + X * (x * 0.010) - v * 0.008, n, 0.0014, x * 1.5);
    }
    black.tube(CENTRE, CENTRE + n * 0.0026, 0.00255, 0.0023, 28);
    metal.tube(CENTRE + n * 0.0026, CENTRE + n * 0.00275, 0.0011, 0.001, 20);
}

fn piping(case: &mut MeshBuilder, metal: &mut MeshBuilder, v: Vec3, n: Vec3) {
    let post = CENTRE - n * 0.024 - X * 0.039;
    metal.casting(post, X * 0.005, v * 0.035, n * 0.022, 0.004);
    let base = CENTRE - n * 0.057;
    case.tube(base, base - n * 0.009, 0.012, 0.009, 24);
    metal.tube(base - n * 0.008, base - n * 0.017, 0.009, 0.009, 6);
    let pipe = fair_curve(
        &[
            base - n * 0.014,
            base - n * 0.026,
            Vec3::new(-0.253, 0.452, -0.119),
            Vec3::new(-0.233, 0.484, -0.133),
            Vec3::new(-0.238, 0.549, -0.147),
            Vec3::new(-0.275, 0.619, -0.151),
            Vec3::new(-0.293, 0.651, -0.151),
        ],
        7,
    );
    metal.conduit(&pipe, 0.0046, 14);
    let brace = Vec3::new(-0.286, 0.640, -0.150);
    case.casting(brace + Z * 0.015, Z * 0.023, X * 0.010, Y * 0.002, 0.004);
    metal.screw(brace + Z * 0.017 - Y * 0.002, -Y, 0.003, 0.15);
}
