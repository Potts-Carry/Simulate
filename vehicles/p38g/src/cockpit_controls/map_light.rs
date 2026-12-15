//! Swivel reading light on the port bow. T.O. 01-75FB-1 fig. 7 and
//! Z-4986 show the head across the cockpit. The two wing scans constrain
//! the upright tube and its bracket. The shortest fitted ball-joint turn
//! between those settings is an interpolation, not a mechanical stop.

use super::{CADMIUM, GRIP_BLACK, control, turn};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fair_curve, fixed, mat};
use glam::Vec3;

const PIVOT: Vec3 = Vec3::new(-0.3417, 0.3193, 0.5195);
const CENTRE: Vec3 = Vec3::new(-0.2937, 0.3112, 0.5074);

fn bracket() -> MeshBuilder {
    let mut plate = MeshBuilder::new();
    let p = PIVOT - Vec3::X * 0.024;
    plate.casting(p, Vec3::Y * 0.016, Vec3::Z * 0.036, Vec3::X * 0.003, 0.005);
    for s in [-1., 1.] {
        plate.screw(
            p + Vec3::Z * s * 0.027 + Vec3::X * 0.003,
            Vec3::X,
            0.004,
            s * 0.77,
        );
    }
    plate.tube(p, PIVOT, 0.014, 0.009, 24);
    plate.ellipsoid(PIVOT, Vec3::splat(0.012), 22, 12);
    plate
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let aim = Vec3::new(1.0856, 0.947, 0.5029);
    let joint = [turn(
        "map_light_aim",
        PIVOT,
        aim.normalize(),
        aim.length(),
        0.,
    )];
    let mut head = MeshBuilder::new();
    let mut fittings = MeshBuilder::new();
    let mut wire = MeshBuilder::new();
    let mut lens = MeshBuilder::new();
    let n = Vec3::new(0.1263, -0.1659, 0.978).normalize();
    let path = "/P38g/CockpitInterior/MapLight";
    head.revolve(
        CENTRE,
        n,
        &[
            [-0.040, 0.],
            [-0.040, 0.013],
            [-0.039, 0.016],
            [-0.037, 0.018],
            [-0.032, 0.018],
            [-0.031, 0.0174],
            [-0.022, 0.0174],
            [-0.021, 0.018],
            [0.034, 0.019],
            [0.040, 0.020],
            [0.047, 0.020],
            [0.048, 0.0194],
            [0.056, 0.0194],
            [0.057, 0.016],
            [0.051, 0.015],
        ],
        44,
    );
    let mouth = CENTRE + n * 0.058;
    fittings.revolve(
        mouth,
        n,
        &[
            [-0.004, 0.019],
            [-0.004, 0.0202],
            [-0.001, 0.0202],
            [0., 0.019],
            [0., 0.016],
            [-0.001, 0.015],
            [-0.006, 0.015],
        ],
        44,
    );
    for end in [-0.034, 0.047] {
        let r = if end > 0. { 0.0201 } else { 0.0181 };
        fittings.tube(CENTRE + end * n, CENTRE + (end + 0.002) * n, r, r, 40);
    }
    lens.revolve(
        mouth,
        n,
        &[
            [-0.008, 0.0155],
            [-0.005, 0.014],
            [-0.0037, 0.011],
            [-0.003, 0.006],
            [-0.0028, 0.],
        ],
        44,
    );
    stem(n, &mut head, &mut fittings, &mut wire);
    vec![
        fixed(
            &format!("{path}/Clamp"),
            P38PartRole::CabinInterior,
            CADMIUM,
            bracket(),
        ),
        control(path, GRIP_BLACK, head, &joint),
        control(&format!("{path}/Rim"), CADMIUM, fittings, &joint),
        control(
            &format!("{path}/Lens"),
            mat([0.021, 0.032, 0.038], 0.23, 0.09),
            lens,
            &joint,
        ),
        control(
            &format!("{path}/Cable"),
            mat([0.05, 0.041, 0.031], 0., 0.68),
            wire,
            &joint,
        ),
    ]
}

fn stem(n: Vec3, head: &mut MeshBuilder, metal: &mut MeshBuilder, wire: &mut MeshBuilder) {
    let axis = (CENTRE - PIVOT).normalize();
    metal.revolve(
        PIVOT,
        axis,
        &[
            [0.006, 0.008],
            [0.012, 0.008],
            [0.012, 0.006],
            [0.026, 0.006],
            [0.026, 0.009],
            [0.032, 0.010],
            [0.039, 0.009],
        ],
        22,
    );
    let back = CENTRE - n * 0.040;
    metal.tube(back, back - n * 0.004, 0.005, 0.005, 6);
    let p = PIVOT - Vec3::Y * 0.008;
    wire.conduit(
        &fair_curve(
            &[
                back,
                back - n * 0.017,
                back - Vec3::new(0.014, 0.013, 0.019),
                p - Vec3::new(-0.022, -0.009, 0.036),
                p,
            ],
            6,
        ),
        0.003,
        12,
    );
    let front = Vec3::X.cross(n).normalize();
    let at = CENTRE + front * 0.018;
    head.casting(at, n * 0.016, Vec3::X * 0.0038, front * 0.0014, 0.002);
    metal.casting(
        at + front * 0.0015,
        n * 0.014,
        Vec3::X * 0.0015,
        front * 0.0006,
        0.001,
    );
    metal.screw(at + n * 0.010 + front * 0.002, front, 0.0034, 0.91);
}
