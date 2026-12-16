//! Fixed return at the back of each side window pocket. The lower
//! forward corner of the right skin returns above the radio leads.

use super::{CADMIUM, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, Y, Z, fixed, mat};
use crate::cockpit_interior::sidewalls::port_liner::GREEN;
use crate::mesh::plate::punched_plate;
use glam::Quat;
use std::f32::consts::FRAC_PI_2;

pub(super) fn prims(a: Vec3, n: Vec3, path: &str) -> Vec<P38MeshPrim> {
    let mut cover = MeshBuilder::new();
    let mut heads = MeshBuilder::new();
    let mut bush = MeshBuilder::new();
    let mut lever = MeshBuilder::new();
    let mut seal = MeshBuilder::new();
    let base = Vec3::new(-0.3964 * n.x, 0.018, 0.192);
    disk(&mut cover, &mut seal, &mut heads, base, n);
    bearing(&mut bush, a, n);
    catch(&mut bush, &mut lever, &mut heads, base, n);
    [
        ("Liner", GREEN, skin(n)),
        ("Returns", GREEN, returns(n, &mut heads)),
        ("Cover", mat([0.22, 0.25, 0.167], 0.23, 0.454), cover),
        ("Gasket", mat([0.026, 0.024, 0.021], 0.12, 0.62), seal),
        ("Heads", mat([0.326, 0.352, 0.23], 0.41, 0.325), heads),
        ("Bearing", CADMIUM, bush),
        ("Pawl", mat([0.40, 0.37, 0.313], 0.68, 0.32), lever),
    ]
    .into_iter()
    .map(|(name, material, mesh)| {
        fixed(
            &format!("{path}/{name}"),
            P38PartRole::CabinInterior,
            material,
            mesh,
        )
    })
    .collect()
}

fn skin(n: Vec3) -> MeshBuilder {
    let mut edge = vec![
        [-0.205, -0.098],
        [-0.205, 0.273],
        [-0.188, 0.2865],
        [0.105, 0.2865],
        [0.115, 0.275],
    ];
    if n.x < 0. {
        edge.extend([
            [0.115, 0.118],
            [0.080, 0.118],
            [0.030, 0.086],
            [0.030, -0.114],
        ]);
    } else {
        edge.push([0.115, -0.114]);
    }
    edge.push([-0.189, -0.114]);
    punched_plate(&edge, 0.0008, &[]).placed(-n * 0.3972, Quat::from_rotation_z(FRAC_PI_2))
}

fn disk(
    panel: &mut MeshBuilder,
    seal: &mut MeshBuilder,
    fasteners: &mut MeshBuilder,
    p: Vec3,
    n: Vec3,
) {
    seal.revolve(
        p,
        n,
        &[
            [0., 0.079],
            [0., 0.088],
            [0.0006, 0.088],
            [0.0006, 0.079],
            [0., 0.079],
        ],
        84,
    );
    panel.revolve(
        p,
        n,
        &[
            [0.0006, 0.],
            [0.0006, 0.0876],
            [0.0021, 0.0876],
            [0.0028, 0.0871],
            [0.0031, 0.0862],
            [0.0031, 0.075],
            [0.0027, 0.073],
            [0.0027, 0.],
        ],
        84,
    );
    // A partial arc is visible in KAR023. Complete the concealed
    // spacing around the back of the cover on the same pitch circle.
    for (i, theta) in [65., 110., 153., 201., 242., 269., 302., 349., 23.]
        .into_iter()
        .enumerate()
    {
        let (s, c) = f32::to_radians(theta).sin_cos();
        let q = p + n * 0.0031 + (Y * c + Z * s) * 0.081;
        fasteners.screw(q, n, 0.0042, i as f32 * 1.318);
    }
    fasteners.screw(p + Y * -0.017 + Z * 0.054 + n * 0.0027, n, 0.0048, -0.51);
}

fn bearing(s: &mut MeshBuilder, a: Vec3, n: Vec3) {
    s.revolve(
        a,
        n,
        &[
            [-0.0317, 0.005],
            [-0.0317, 0.0138],
            [-0.0297, 0.0138],
            [-0.0282, 0.0129],
            [-0.027, 0.0098],
            [-0.016, 0.0091],
            [-0.013, 0.0103],
            [-0.011, 0.0103],
            [-0.0102, 0.0096],
            [-0.0102, 0.0071],
            [-0.0068, 0.0071],
            [-0.0068, 0.005],
            [-0.0317, 0.005],
        ],
        40,
    );
}

fn catch(
    bush: &mut MeshBuilder,
    lever: &mut MeshBuilder,
    heads: &mut MeshBuilder,
    p: Vec3,
    n: Vec3,
) {
    let a = p - Y * 0.048 + Z * 0.035;
    bush.revolve(
        a,
        n,
        &[
            [0.0027, 0.],
            [0.0027, 0.0115],
            [0.0045, 0.0115],
            [0.0056, 0.0099],
            [0.006, 0.0079],
            [0.012, 0.0074],
            [0.013, 0.0085],
            [0.014, 0.0085],
            [0.014, 0.],
        ],
        32,
    );
    let start = a + n * 0.0167;
    let d = (-Y + n * 0.32 + Z * 0.19).normalize();
    let u = n.cross(d).normalize();
    let tip = start + d * 0.054;
    lever.revolve(
        start,
        n,
        &[
            [-0.0027, 0.],
            [-0.0027, 0.008],
            [0.002, 0.008],
            [0.003, 0.0065],
            [0.003, 0.],
        ],
        32,
    );
    heads.screw(start + n * 0.003, n, 0.0041, 0.65);
    lever.casting(
        start + d * 0.026,
        d * 0.026,
        u * 0.0052,
        d.cross(u) * 0.0022,
        0.004,
    );
    lever.casting(
        tip - d * 0.005,
        d * 0.014,
        u * 0.0077,
        d.cross(u) * 0.0034,
        0.006,
    );
}

// Land each return on the narrow flange, clear of the frame's
// fastener row and the longitudinal beads at both ends of the plate.
fn returns(n: Vec3, heads: &mut MeshBuilder) -> MeshBuilder {
    let mut folds = MeshBuilder::new();
    for fs in [135., 145.5625] {
        let rib = crate::cockpit_interior::sidewalls::station_frame(-n.x, fs);
        for (lo, hi) in [(-0.09, -0.027), (0.028, 0.11), (0.122, 0.24)] {
            if fs == 135. && lo < 0.12 {
                continue;
            }
            let mut rows = Vec::new();
            for p in rib.iter().filter(|p| p.z > lo && p.z < hi) {
                let back = *p + n * 0.010 - Y * 0.0074;
                let face = Vec3::new(-n.x * 0.398, back.y - 0.0046, back.z);
                let u = Y * 0.0016;
                let v = Y * 0.0055;
                rows.push(vec![back - u, back + u, face + v, face - v]);
            }
            folds.loft(&rows, true, crate::mesh::Inside::Axis);
            for (i, pair) in rows.windows(2).enumerate() {
                if i % 2 == 0
                    && let [lower, upper] = pair
                    && let (Some(a), Some(b)) = (lower.last(), upper.last())
                {
                    let pos = a.midpoint(*b) + n * 0.0016 + Y * 0.0055;
                    heads.revolve(
                        pos,
                        n,
                        &[
                            [0., 0.],
                            [0., 0.0037],
                            [0.00045, 0.0039],
                            [0.0012, 0.0034],
                            [0.0016, 0.0024],
                            [0.00185, 0.],
                        ],
                        20,
                    );
                }
            }
        }
    }
    folds
}
