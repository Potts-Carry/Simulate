//! The two wing views locate the crank boss independently of the
//! handgrip. The throw, shaft rake and hidden bearing are estimates.

mod scale;
use super::{
    GRIP_WORN, Inside, KNOB_IVORY, MeshBuilder, P38MeshPrim, Parts, Vec3, WORN_STEEL, X, control,
    turn,
};

const AXLE: Vec3 = Vec3::new(-0.0101, 0.41865, -0.1214);
const GRIP: Vec3 = Vec3::new(0.025, 0.357, -0.0962);

fn shaft() -> Vec3 {
    Vec3::new(-0.221, -0.124, 1.).normalize()
}

pub(super) fn crank(p: &mut Parts) -> Vec<P38MeshPrim> {
    let plate = scale::plate(p);
    let n = shaft();
    // Positive trim commands a negative yaw moment in p38g.xml.
    // The L-1 manual, section IV para. 4g, puts left trim counterclockwise.
    let joint = [turn("trim_rudder", AXLE, n, 2.36, 0.)];
    let mut spindle = MeshBuilder::new();
    let mut arm = MeshBuilder::new();
    let mut hand = MeshBuilder::new();
    spindle.revolve(
        AXLE,
        n,
        &[
            [-0.0415, 0.],
            [-0.0415, 0.0072],
            [-0.027, 0.0072],
            [-0.0265, 0.00833],
            [-0.0255, 0.00833],
            [-0.025, 0.00741],
            [-0.019, 0.008],
            [-0.015, 0.0075],
            [-0.013, 0.0085],
            [-0.012, 0.0085],
            [-0.011, 0.0074],
            [-0.003, 0.0075],
            [0.001, 0.008],
            [0.001, 0.],
        ],
        32,
    );
    spindle.screw(AXLE + n * 0.0088, n, 0.0043, -0.51);
    let end = GRIP - n * 0.0127;
    spindle.tube(end - n * 0.0043, end + n * 0.007, 0.005, 0.005, 20);
    hand.revolve(
        GRIP,
        n,
        &[
            [-0.008, 0.],
            [-0.008, 0.0048],
            [-0.008, 0.010],
            [-0.007, 0.011],
            [-0.004, 0.01108],
            [0.002, 0.01108],
            [0.005, 0.0105],
            [0.006, 0.009],
            [0.006, 0.004],
            [0.006, 0.],
        ],
        36,
    );
    spindle.screw(GRIP + n * 0.006, n, 0.0034, 0.49);
    lever(&mut arm, n, end);
    let path = "/P38g/CockpitInterior/RudderTab";
    let mut parts = vec![
        control(path, WORN_STEEL, spindle, &joint),
        control(&format!("{path}/Pointer"), GRIP_WORN, arm, &joint),
        control(&format!("{path}/Handle"), KNOB_IVORY, hand, &joint),
    ];
    parts.extend(plate);
    parts.extend(scale::scale());
    parts
}

fn lever(mesh: &mut MeshBuilder, n: Vec3, end: Vec3) {
    let axis = (end - AXLE).normalize();
    let side = n.cross(axis).normalize();
    // The handle is higher than the root and flares around the pin.
    let rows = [
        (-0.010, 0., 0.0016, 0.0015),
        (-0.008, 0., 0.0075, 0.006),
        (-0.002, 0., 0.011, 0.0088),
        (0.002, 0., 0.011, 0.0088),
        (0.010, 0.002, 0.010, 0.0075),
        (0.025, 0.004, 0.009, 0.0065),
        (0.051, 0.0027, 0.0077, 0.0054),
        (0.064, 0.0016, 0.0082, 0.0048),
        (0.073, 0.00093, 0.008, 0.0047),
        (0.078, 0., 0.0062, 0.005),
        (0.081, 0., 0.002, 0.003),
    ]
    .map(|(d, z, w, h)| {
        let c = AXLE + axis * d + n * z;
        (0..20)
            .map(|k| {
                let (s, r) = (std::f32::consts::TAU * k as f32 / 20.).sin_cos();
                c + side * r * w + n * s * h
            })
            .collect()
    });
    mesh.loft(&rows, false, Inside::Axis);
    let dirs = side.cross(n);
    for (ring, d, sign) in [(rows.first(), -0.010, -1.), (rows.last(), 0.081, 1.)] {
        if let Some(row) = ring {
            mesh.cast_face(row, AXLE + axis * d, dirs * sign);
        }
    }
}
