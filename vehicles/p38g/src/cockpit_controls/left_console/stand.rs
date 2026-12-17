//! The face and lower return under the port console. Fasteners at
//! the rear constrain the step. The forward run of the bright line is
//! visible on the floor of 061019-F-1234P-003. Its shape behind the
//! gauge, the hidden brackets and the attachment below the lip are inferred.

use super::{GRIP_BLACK, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, Y, Z, fixed, mat, oxygen};
use crate::cockpit_controls::floor::FOOTWAY_Z;
use crate::mesh::fair_curve;

const FLOOR: f32 = FOOTWAY_Z + 0.0005;
const UNION: Vec3 = Vec3::new(-0.245, 0.532, -0.164);

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut shell = MeshBuilder::new();
    let mut steel = MeshBuilder::new();
    let mut wire = MeshBuilder::new();
    let mut tube = MeshBuilder::new();
    upright(&mut shell, &mut steel);
    return_lead(&mut wire, &mut steel);
    plumbing(&mut tube, &mut steel);
    mounts(&mut shell, &mut steel);
    [
        ("", mat([0.021, 0.020, 0.016], 0.27, 0.47), shell),
        ("/Hardware", mat([0.273, 0.251, 0.211], 0.71, 0.29), steel),
        ("/Conduit", GRIP_BLACK, wire),
        ("/Tube", mat([0.466, 0.438, 0.391], 0.78, 0.22), tube),
    ]
    .into_iter()
    .map(|(suffix, material, mesh)| {
        fixed(
            &format!("/P38g/CockpitInterior/PortStand{suffix}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .collect()
}

fn upright(shell: &mut MeshBuilder, steel: &mut MeshBuilder) {
    let yz = [
        [0.327, -0.117],
        [0.691, -0.117],
        [0.685, -0.221],
        [0.667, -0.236],
        [0.341, -0.236],
        [0.328, -0.212],
    ];
    shell.folded_channel(&[-0.383, -0.308].map(|x| yz.map(|[y, z]| Vec3::new(x, y, z)).to_vec()));
    let ledge = [
        [-0.3085, 0.403],
        [-0.265, 0.403],
        [-0.261, 0.407],
        [-0.261, 0.510],
        [-0.264, 0.514],
        [-0.287, 0.515],
        [-0.291, 0.519],
        [-0.291, 0.551],
        [-0.294, 0.555],
        [-0.3085, 0.555],
    ];
    shell.folded_channel(&[FLOOR, -0.107].map(|z| ledge.map(|[x, y]| Vec3::new(x, y, z)).to_vec()));
    for (i, (y, z)) in [
        (0.411, -0.1265),
        (0.445, -0.135),
        (0.443, -0.153),
        (0.439, -0.198),
        (0.435, -0.228),
        (0.505, -0.130),
        (0.505, -0.162),
        (0.505, -0.185),
        (0.505, -0.231),
    ]
    .into_iter()
    .enumerate()
    {
        let p = Vec3::new(-0.261, y, z);
        shell.tube(p, p + X * 0.0012, 0.005, 0.005, 20);
        steel.screw(p + X * 0.0012, X, 0.00355, 1.17 * i as f32);
    }
    let lip = Vec3::new(-0.2606, 0.5095, -0.170);
    steel.tube(lip - Z * 0.066, lip + Z * 0.063, 0.001, 0.001, 8);
    for y in [0.337, 0.675] {
        for z in [-0.133, -0.181, -0.219] {
            steel.screw(Vec3::new(-0.308, y, z), X, 0.003, 27. * y + 38. * z);
        }
    }
}

fn plumbing(tube: &mut MeshBuilder, steel: &mut MeshBuilder) {
    let n = oxygen::orientation() * (-Y);
    let outlet = oxygen::CENTRE - n * 0.065;
    let path = fair_curve(
        &[
            outlet,
            Vec3::new(-0.259, 0.429, -0.089),
            Vec3::new(-0.252, 0.433, -0.090),
            Vec3::new(-0.242, 0.437, -0.090),
            Vec3::new(-0.237, 0.444, -0.091),
            Vec3::new(-0.237, 0.458, -0.096),
            Vec3::new(-0.242, 0.495, -0.112),
            Vec3::new(-0.245, 0.523, -0.121),
            Vec3::new(-0.245, 0.530, -0.125),
            Vec3::new(-0.245, 0.532, -0.132),
            UNION + Z * 0.012,
        ],
        5,
    );
    tube.conduit(&path, 0.0038, 16);
    steel.tube(UNION + Z * 0.011, UNION + Z * 0.024, 0.007, 0.0065, 6);
    steel.revolve(
        UNION,
        Z,
        &[
            [-0.015, 0.],
            [-0.015, 0.009],
            [-0.010, 0.0095],
            [-0.006, 0.0115],
            [0.006, 0.0115],
            [0.012, 0.009],
            [0.013, 0.0075],
            [0.013, 0.],
        ],
        32,
    );
    steel.tube(UNION - Z * 0.027, UNION - Z * 0.013, 0.0075, 0.008, 6);
    tube.tube(UNION - Z * 0.060, UNION - Z * 0.026, 0.0046, 0.0046, 16);
    let foot = UNION.with_z(FLOOR);
    steel.tube(foot, foot + Z * 0.009, 0.009, 0.009, 24);
    steel.tube(foot + Z * 0.008, foot + Z * 0.017, 0.007, 0.006, 6);
    horizontal(tube, steel);
}

fn horizontal(tube: &mut MeshBuilder, steel: &mut MeshBuilder) {
    let p = UNION + Y * 0.020;
    steel.tube(UNION + Y * 0.007, p, 0.007, 0.008, 6);
    let run = fair_curve(
        &[
            p - Y * 0.001,
            Vec3::new(-0.250, 0.568, -0.170),
            Vec3::new(-0.262, 0.585, -0.195),
            Vec3::new(-0.278, 0.610, -0.219),
            Vec3::new(-0.283, 0.625, -0.227),
            Vec3::new(-0.286, 0.644, -0.229),
            Vec3::new(-0.296, 0.663, -0.229),
            Vec3::new(-0.303, 0.682, -0.229),
            Vec3::new(-0.320, 0.706, -0.229),
            Vec3::new(-0.3205, 0.770, -0.229),
        ],
        6,
    );
    tube.conduit(&run, 0.0036, 14);
    // Set the foot toward the liner, clear of the heel latch at the
    // bottom of the swing. The tube bends inboard into its socket.
    let anchor = Vec3::new(-0.3205, 0.772, FLOOR);
    steel.casting(anchor + Z * 0.006, X * 0.012, Y * 0.006, Z * 0.006, 0.003);
    steel.tube(anchor + Z * 0.006, anchor + Z * 0.016, 0.0078, 0.006, 6);
    steel.screw(anchor + X * 0.00935 + Z * 0.012, Z, 0.00235, -1.);
}

fn return_lead(wire: &mut MeshBuilder, steel: &mut MeshBuilder) {
    let start = Vec3::new(-0.30665, 0.544, -0.056);
    let end = Vec3::new(-0.281, 0.530, FLOOR);
    steel.tube(start, start + X * 0.008, 0.009, 0.009, 6);
    wire.tube(start + X * 0.007, start + X * 0.024, 0.008, 0.0056, 20);
    steel.tube(start + X * 0.018, start + X * 0.025, 0.0068, 0.0068, 20);
    let curve = fair_curve(
        &[
            start + X * 0.023,
            Vec3::new(-0.276, 0.538, -0.053),
            Vec3::new(-0.269, 0.523, -0.042),
            Vec3::new(-0.264, 0.513, -0.042),
            Vec3::new(-0.266, 0.511, -0.054),
            Vec3::new(-0.273, 0.516, -0.086),
            Vec3::new(-0.278, 0.526, -0.126),
            Vec3::new(-0.278, 0.527, -0.190),
            end + Z * 0.008,
        ],
        6,
    );
    wire.conduit(&curve, 0.0037, 14);
    steel.tube(end, end + Z * 0.008, 0.009, 0.007, 20);
    wire.tube(end + Z * 0.007, end + Z * 0.018, 0.0057, 0.0052, 16);
}

fn mounts(shell: &mut MeshBuilder, steel: &mut MeshBuilder) {
    let head = UNION + X * 0.009;
    steel.tube(head, head + X * 0.006, 0.007, 0.0067, 20);
    steel.screw(head + X * 0.006, X, 0.0046, -0.41);
    let root = UNION - X * 0.046 + Y * 0.014;
    shell.casting(root + X * 0.003, Y * 0.016, Z * 0.039, X * 0.0031, 0.005);
    for s in [-1., 1.] {
        steel.screw(root + X * 0.0061 + Z * (s * 0.030), X, 0.0035, 0.17 * s);
    }
    let lip = UNION - X * 0.024 + Y * 0.013;
    shell.casting(lip + Z * 0.005, X * 0.0165, Y * 0.011, Z * 0.002, 0.003);
}
