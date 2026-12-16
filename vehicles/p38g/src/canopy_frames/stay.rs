//! Detachable right-hand stay visible in USAAF 53021AC, 6 March 1943:
//! <https://pacificwrecks.com/people/veterans/bong/1943/342-fh-001140.html>.
//! The raised rail sets the working length. The pivot, socket profile
//! and path into the closed hood are a visual reconstruction.

use glam::{Quat, Vec3};

use super::carried;
use crate::canopy::{HATCH_OPEN_RAD, hatch_hinge};
use crate::cockpit_controls::turn;
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};

const PIVOT: Vec3 = Vec3::new(0.273, 0.291, 0.721);
const TIP_R: f32 = 0.00432;

struct Stay {
    end: Vec3,
    axis: Vec3,
    swing: f32,
}

impl Stay {
    fn fit(hinge: Vec3) -> Self {
        // In the side elevation the fixed pin lies on the bisector
        // of the clip's closed and open radii. That keeps one rod
        // length in both positions without scaling the mesh.
        let z = 0.690;
        let bisector = PIVOT - hinge;
        let theta = bisector.z.atan2(bisector.y) - 0.5 * HATCH_OPEN_RAD;
        let y = hinge.y + (z - hinge.z) / theta.tan();
        let end = Vec3::new(0.263, y, z);
        let raised = hinge + Quat::from_rotation_x(HATCH_OPEN_RAD) * (end - hinge);
        let (a, b) = (end - PIVOT, raised - PIVOT);
        // Both directions make the same angle with any axis in their
        // bisecting plane. A canted bearing swings the tip clear of
        // the side rail before the arc would pass through the sheet.
        let (s, c) = 72_f32.to_radians().sin_cos();
        let axis = a.cross(b).normalize() * c - (a + b).normalize() * s;
        let u = a.reject_from_normalized(axis);
        let v = b.reject_from_normalized(axis);
        let swing = axis.dot(u.cross(v)).atan2(u.dot(v));
        Self { end, axis, swing }
    }
}

fn prop(stay: &Stay) -> P38MeshPrim {
    let mut mesh = MeshBuilder::new();
    let along = (stay.end - PIVOT).normalize();
    let l = PIVOT.distance(stay.end);
    mesh.revolve(
        PIVOT,
        along,
        &[
            [0., 0.],
            [0., 0.0033],
            [0.003, 0.0036],
            [0.007, 0.0036],
            [0.010, 0.0025],
            [0.019, 0.0025],
            [0.020, 0.0020],
            [l - 0.021, 0.0020],
            [l - 0.020, 0.00254],
            [l - 0.006, 0.00254],
            [l - 0.005, 0.0021],
            [l - 0.002, 0.0021],
            [l - 0.002, 0.],
        ],
        20,
    );
    mesh.ellipsoid(stay.end, Vec3::splat(TIP_R), 24, 12);
    mesh.revolve(
        PIVOT,
        stay.axis,
        &[
            [-0.0047, 0.],
            [-0.0047, 0.0025],
            [-0.0034, 0.0042],
            [-0.001, 0.0048],
            [0.0035, 0.0048],
            [0.0045, 0.0040],
            [0.0045, 0.0026],
            [0.00955, 0.0026],
            [0.00955, 0.],
        ],
        24,
    );
    let mut rod = fixed(
        "/P38g/Canopy/HatchStay/Rod",
        P38PartRole::CabinExterior,
        mat([0.48, 0.45, 0.39], 0.67, 0.32),
        mesh,
    );
    rod.control_joints
        .push(turn("canopy_hatch", PIVOT, stay.axis, stay.swing, 0.));
    rod
}

fn foot(axis: Vec3) -> P38MeshPrim {
    let mut mesh = MeshBuilder::new();
    // A running fit around the inclined journal leaves the right
    // catch free to turn with the hood shut or raised.
    let p = PIVOT + axis * 0.0089;
    mesh.revolve(
        p,
        axis,
        &[
            [-0.00385, 0.0028],
            [-0.00385, 0.0057],
            [-0.003, 0.0064],
            [0.003, 0.0064],
            [0.00385, 0.006],
            [0.00385, 0.0028],
            [-0.00385, 0.0028],
        ],
        24,
    );
    let root = PIVOT + axis * 0.0141;
    let u = axis.any_orthonormal_vector();
    mesh.casting(
        root,
        u * 0.0053,
        axis.cross(u) * 0.0053,
        axis * 0.00155,
        0.0011,
    );
    offset_arm(&mut mesh, root);
    fixed(
        "/P38g/Canopy/HatchStay/Bearing",
        P38PartRole::CabinExterior,
        mat([0.207, 0.214, 0.171], 0.41, 0.49),
        mesh,
    )
}

// The support joggles under the leading lip. A straight bracket
// extended along the fuselage would block the latch at mid travel.
fn offset_arm(mesh: &mut MeshBuilder, root: Vec3) {
    let anchor = Vec3::new(0.320, 0.3271, 0.715);
    let nodes = [
        root,
        Vec3::new(0.279, 0.3035, 0.715),
        Vec3::new(0.295, 0.30335, 0.709),
        Vec3::new(0.303, 0.30335, 0.708),
        Vec3::new(0.312, 0.3037, 0.711),
        Vec3::new(0.3165, 0.3045, 0.714),
        Vec3::new(0.3185, 0.3062, 0.715),
        Vec3::new(0.320, 0.310, 0.715),
        anchor,
    ];
    let mut rows = Vec::new();
    let mut from = nodes.into_iter().peekable();
    let mut a = nodes.first().copied().unwrap_or(root);
    while let Some(p) = from.next() {
        let b = from.peek().copied().unwrap_or(p);
        let normal = Vec3::Z.cross(b - a).normalize_or(Vec3::Y);
        rows.push(
            [
                (-1.13, -1.92),
                (-0.78, -2.25),
                (0.78, -2.25),
                (1.13, -1.92),
                (1.13, 1.92),
                (0.78, 2.25),
                (-0.78, 2.25),
                (-1.13, 1.92),
            ]
            .map(|(x, z)| p + (normal * x + Vec3::Z * z) * 0.001)
            .to_vec(),
        );
        a = p;
    }
    mesh.folded_channel(&rows);
    mesh.casting(
        anchor,
        Vec3::X * 0.0045,
        Vec3::Y * 0.00145,
        Vec3::Z * 0.0081,
        0.0009,
    );
    for t in [-1., 1.] {
        mesh.screw(
            anchor + Vec3::Z * (t * 0.0052) - Vec3::Y * 0.00145,
            -Vec3::Y,
            0.00213,
            t * 1.95,
        );
    }
}

fn saddle(end: Vec3, hinge: Vec3) -> P38MeshPrim {
    let mut mesh = MeshBuilder::new();
    let centre = end - hinge;
    let rings = [0.0001, 0.0009, 0.00625, 0.007].map(|y: f32| {
        let gap = TIP_R + 0.00018;
        let width = if y.abs() > 0.0065 { 0.0006 } else { 0. };
        [
            (-0.0031 + width, -gap),
            (gap, -gap),
            (gap, 0.0063 - width),
            (gap + 0.0006, 0.0069 - width),
            (0.0108, 0.0069 - width),
            (0.0114, 0.0060 - width),
            (0.0114, -0.003),
            (0.007, -0.007 + width),
            (0.005, -0.0078 + width),
            (-0.0032 + width, -0.0078 + width),
            (-0.004 + width, -0.0069 + width),
            (-0.004 + width, -0.0051),
        ]
        .map(|(x, z)| centre + Vec3::new(x, y, z))
        .to_vec()
    });
    mesh.folded_channel(&rings);
    carried(
        "/P38g/Canopy/HatchFrames/StayClip",
        hinge,
        mat([0.183, 0.16, 0.116], 0.65, 0.36),
        mesh,
    )
}

pub(super) fn prims() -> [P38MeshPrim; 3] {
    let hinge = hatch_hinge();
    let stay = Stay::fit(hinge);
    [prop(&stay), foot(stay.axis), saddle(stay.end, hinge)]
}
