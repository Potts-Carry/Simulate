//! Pressed pedals, toe hinges and carriage rails. The mounting frame
//! remains at FS 95. The measured heel bar is aft of it. Z-4986 and the
//! right wing negative constrain the hole spacing and the offset between
//! pedal positions. T.O. 01-75FB-1 fig. 6 shows the outboard lock.

mod fuel;
pub(super) mod pedestal;

use super::{CADMIUM, ENAMEL_BLACK, GRIP_WORN, WORN_STEEL, control};
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::{
    Inside, MeshBuilder, P38ControlJoint, P38MeshPrim, P38PartRole, fixed, plate::punched_plate,
};
use glam::{Quat, Vec3};

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const LEAN: f32 = 0.402;
const HALF_TRAVEL: f32 = 0.075;
const HALF_SPAN: f32 = 0.062;

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut prims = fuel::selectors();
    prims.extend(pedestal::prims());
    for side in [-1., 1.] {
        prims.extend(pedal(side));
    }
    prims
}

fn pedal(side: f32) -> Vec<P38MeshPrim> {
    let contract = p38g_cockpit_contract();
    let mount = Vec3::new(
        side * 0.196,
        contract.rudder_pedal_pivot_y_m,
        contract.floor_z_m[0] + 0.032,
    );
    let heel = Vec3::new(mount.x, 0.775, -0.171);
    let joint = [P38ControlJoint {
        channel: "yaw",
        origin_m: mount.to_array(),
        axis: Y.to_array(),
        per_unit: side * HALF_TRAVEL,
        rest: 0.,
        slides: true,
    }];
    let mut frame = MeshBuilder::new();
    let mut pins = MeshBuilder::new();
    let mut rubber = MeshBuilder::new();
    let mut guides = MeshBuilder::new();
    let rotate = Quat::from_rotation_x(-LEAN);
    let face = heel + Vec3::new(0., 0.052, 0.034);
    let plate = pedal_plate().placed(face, rotate);
    let up = rotate * Z;
    heel_return(&mut frame, &mut pins, heel, face - up * 0.020);
    toe(&mut frame, &mut pins, &mut rubber, face + up * 0.097, up);
    carriage(&mut frame, &mut pins, heel, side);
    rails(&mut guides, mount, heel, side);
    let name = if side < 0. { "Left" } else { "Right" };
    let path = format!("/P38g/CockpitInterior/RudderPedal{name}");
    vec![
        control(&path, CADMIUM, plate, &joint),
        control(&format!("{path}/Carriage"), ENAMEL_BLACK, frame, &joint),
        control(&format!("{path}/Hinges"), WORN_STEEL, pins, &joint),
        control(&format!("{path}/Treads"), GRIP_WORN, rubber, &joint),
        fixed(
            &format!("{path}/Rails"),
            P38PartRole::CabinInterior,
            ENAMEL_BLACK,
            guides,
        ),
    ]
}

fn pedal_plate() -> MeshBuilder {
    let w = HALF_SPAN;
    let outline = [
        [-w, -0.020],
        [-w, 0.092],
        [-w + 0.006, 0.098],
        [w - 0.006, 0.098],
        [w, 0.092],
        [w, -0.020],
    ];
    let bores = [0., 0.039, 0.078]
        .into_iter()
        .flat_map(|h| [-0.037, 0., 0.037].map(|x| ([x, h], 0.0133)))
        .collect::<Vec<_>>();
    punched_plate(&outline, 0.0019, &bores)
}

fn heel_return(frame: &mut MeshBuilder, metal: &mut MeshBuilder, heel: Vec3, edge: Vec3) {
    let w = HALF_SPAN;
    let rings = (0..=12)
        .map(|i| {
            let t = i as f32 / 12.;
            let dir = (edge - heel).normalize();
            let p = heel.lerp(edge, t) + Vec3::new(0., 0.007, -0.013) * (t * (1. - t) * 4.);
            let n = dir.cross(X) * 0.0019;
            vec![p - X * w - n, p + X * w - n, p + X * w + n, p - X * w + n]
        })
        .collect::<Vec<_>>();
    metal.loft(&rings, true, Inside::Axis);
    metal.revolve(
        heel,
        X,
        &[
            [-0.082, 0.007],
            [-0.076, 0.007],
            [-0.076, 0.011],
            [-0.066, 0.011],
            [-0.064, 0.008],
            [-0.060, 0.009],
            [0.060, 0.009],
            [0.064, 0.008],
            [0.066, 0.011],
            [0.076, 0.011],
            [0.076, 0.007],
            [0.082, 0.007],
        ],
        32,
    );
    for s in [-1., 1.] {
        let end = heel + X * 0.082 * s;
        metal.screw(end, X * s, 0.005, s * 0.73);
        let at = heel + X * 0.069 * s;
        frame.casting(at - Z * 0.014, Y * 0.012, Z * 0.027, X * 0.004, 0.008);
    }
}

fn toe(
    frame: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    grip: &mut MeshBuilder,
    pin: Vec3,
    up: Vec3,
) {
    let n = X.cross(up);
    frame.tube(pin - X * 0.065, pin + X * 0.065, 0.006, 0.006, 24);
    let u = (up - n * 0.15).normalize();
    let normal = X.cross(u);
    let at = pin + u * 0.025;
    metal.casting(at, X * 0.062, u * 0.024, normal * 0.003, 0.006);
    for k in [-1., 0., 1.] {
        grip.casting(
            at + normal * 0.003 + u * k * 0.012,
            X * 0.055,
            u * 0.004,
            normal * 0.002,
            0.003,
        );
    }
    for s in [-1., 1.] {
        let a = pin + X * 0.054 * s;
        metal.tube(a - X * 0.009, a + X * 0.009, 0.007, 0.007, 20);
        frame.screw(pin + X * 0.065 * s, X * s, 0.004, s);
        let end = pin + X * 0.061 * s;
        frame.casting(end - up * 0.058, up * 0.059, n * 0.006, X * 0.001, 0.003);
    }
}

fn carriage(frame: &mut MeshBuilder, metal: &mut MeshBuilder, heel: Vec3, side: f32) {
    for sign in [-1., 1.] {
        let top = heel + X * 0.069 * sign;
        let fork = top + Y * 0.080 - Z * 0.110;
        frame.casting(fork, Y * 0.058, X * 0.013, Z * 0.008, 0.004);
        frame.tube(top, fork, 0.009, 0.011, 16);
        frame.tube(top, fork + Y * 0.054, 0.006, 0.008, 16);
        metal.tube(fork - Y * 0.031, fork + Y * 0.044, 0.012, 0.012, 18);
    }
    let s = X * side;
    let lock = heel + s * 0.079;
    let head = lock + Vec3::new(0., 0.057, 0.089);
    frame.tube(lock, head, 0.004, 0.0055, 14);
    frame.revolve(
        head,
        (head - lock).normalize(),
        &[
            [-0.01, 0.006],
            [0., 0.008],
            [0.019, 0.008],
            [0.022, 0.006],
            [0.023, 0.],
        ],
        20,
    );
    metal.tube(lock - s * 0.004, lock + s * 0.005, 0.012, 0.012, 6);
    metal.screw(lock + s * 0.005, s, 0.005, -0.81 * side);
}

fn rails(frame: &mut MeshBuilder, mount: Vec3, heel: Vec3, side: f32) {
    for sign in [-1., 1.] {
        let front = mount + X * sign * 0.069;
        let rear = Vec3::new(front.x, heel.y - 0.060, front.z);
        frame.tube(rear, front, 0.007, 0.007, 18);
        frame.casting(front - Y * 0.012, X * 0.018, Z * 0.026, Y * 0.010, 0.005);
        for p in [rear, front - Y * 0.028] {
            frame.casting(p - Z * 0.021, Y * 0.012, X * 0.016, Z * 0.011, 0.004);
            frame.screw(p - Z * 0.010 + X * side * 0.010, Z, 0.003, 0.64 * sign);
        }
    }
}
