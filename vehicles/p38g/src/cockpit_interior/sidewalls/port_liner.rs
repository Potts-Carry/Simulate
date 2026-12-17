//! Port lining in 061019-F-1234P-003. The four bright heads behind
//! the levers and the folded edge set its slope. Figure 6 of T.O.
//! 01-75FB-1 also shows a return under the edge of the hood.
//! The wall offset, thickness and relief behind the quadrant are inferred.

use crate::mesh::{
    MeshBuilder, P38Material, P38MeshPrim, P38PartRole, fixed, mat,
    plate::{punched_plate, slotted_plate},
};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
pub(crate) const FACE: f32 = -0.392;
pub(crate) const TOP: f32 = 0.2865;
const SKIN: f32 = 0.0016;
const SLOPE: f32 = 0.085;
pub(crate) const GREEN: P38Material = mat([0.192, 0.222, 0.158], 0.17, 0.504);

fn rise(y: f32) -> f32 {
    0.259 - (y - 0.33) * SLOPE
}

fn lining() -> MeshBuilder {
    let outline = [
        [0.116, -0.18],
        [0.116, 0.269],
        [0.142, TOP - SKIN],
        [0.302, TOP - SKIN],
        [0.315, 0.279],
        [0.33, rise(0.33)],
        [0.812, rise(0.812)],
        [0.82, 0.219],
        [0.82, -0.165],
        [0.807, -0.180],
    ];
    let slots = [
        ([0.369, 0.105], [0.0108, 0.0146]),
        ([0.653, 0.105], [0.0112, 0.015]),
        ([0.369, -0.106], [0.0108, 0.0146]),
        ([0.653, -0.106], [0.0112, 0.015]),
        ([0.540, 0.172], [0.108, 0.0208]),
    ];
    slotted_plate(&outline, SKIN * 0.5, &[], &slots)
        .placed(X * (FACE - SKIN * 0.5), Quat::from_rotation_z(FRAC_PI_2))
}

fn bent_edge(trim: &mut MeshBuilder) {
    trim.casting(
        Vec3::new(-0.406, 0.221, TOP - SKIN * 0.5),
        Y * 0.078,
        X * 0.014,
        Z * (SKIN * 0.5),
        0.002,
    );
    let y = 0.574;
    let u = (Y - Z * SLOPE).normalize();
    let v = X.cross(u);
    let root = Vec3::new(FACE, y, rise(y) - 0.0024);
    trim.casting(root + 0.0013 * X, u * 0.239, v * 0.00235, X * 0.0013, 0.002);
}

fn rivets(heads: &mut MeshBuilder) {
    for j in 0..=7 {
        let y = 0.4987 + j as f32 * 0.02655;
        let p = Vec3::new(FACE, y, rise(y) - 0.0098);
        heads.revolve(
            p,
            X,
            &[
                [0., 0.],
                [0., 0.0044],
                [0.0004, 0.0047],
                [0.0011, 0.0041],
                [0.0017, 0.0029],
                [0.002, 0.],
            ],
            20,
        );
    }
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut housing = MeshBuilder::new();
    let mut well = MeshBuilder::new();
    let mut edge = MeshBuilder::new();
    inlet(&mut housing, &mut well, &mut edge);
    let plate = lining();
    let mut trim = MeshBuilder::new();
    let mut heads = MeshBuilder::new();
    bent_edge(&mut trim);
    rivets(&mut heads);
    [
        ("Skin", GREEN, plate),
        ("Arrow", mat([0.73, 0.715, 0.65], 0.06, 0.48), arrow()),
        ("Vent", GREEN, housing),
        ("Throat", mat([0.011, 0.01, 0.009], 0.14, 0.58), well),
        ("Catch", mat([0.47, 0.433, 0.35], 0.63, 0.349), edge),
        ("Fold", GREEN, trim),
        ("Heads", mat([0.356, 0.383, 0.248], 0.36, 0.37), heads),
    ]
    .into_iter()
    .map(|(name, mat, mesh)| {
        fixed(
            &format!("/P38g/CockpitInterior/PortLiner/{name}"),
            P38PartRole::CabinInterior,
            mat,
            mesh,
        )
    })
    .collect()
}

// Return from the crease towards the sewn edge. Around FS 115 the
// cord pulls inboard of the sheet over the flange of the frame.
pub(in crate::cockpit_interior) fn upper_fold(pipe: &[Vec3]) -> P38MeshPrim {
    let mut fold = MeshBuilder::new();
    let mut sections = Vec::new();
    for (i, &p) in pipe.iter().enumerate() {
        if !(0.33..0.813).contains(&p.y) {
            continue;
        }
        let foot = Vec3::new(FACE - SKIN * 0.5, p.y, rise(p.y));
        let slope = (p - foot).normalize_or(Z);
        // A constant radial offset clips the cord on steep runs.
        // Resolve the clearance normal to each adjacent segment.
        let cosine = [i.saturating_sub(1), i + 1]
            .into_iter()
            .filter_map(|k| pipe.get(k))
            .filter_map(|q| (*q - p).try_normalize())
            .map(|v| v.cross(slope).length())
            .fold(1., f32::min);
        let top = p - slope * (0.00495 / cosine.max(0.40));
        let back = Y.cross(slope).normalize_or(X) * SKIN * 0.5;
        sections.push(vec![
            foot - X * SKIN * 0.5,
            top - back,
            top + back,
            foot + X * SKIN * 0.5,
        ]);
    }
    fold.folded_channel(&sections);
    fixed(
        "/P38g/CockpitInterior/PortLiner/Return",
        P38PartRole::CabinInterior,
        GREEN,
        fold,
    )
}

// T.O. 01-75FB-1 figs. 9 and 10 resolve the mouth beneath the
// COLD AIR stencil. The stand-off and the partially covered shutter
// are estimates. The rim needs a return inside the throat.
const VENT: Vec3 = Vec3::new(FACE, 0.170, -0.070);
fn inlet(paint: &mut MeshBuilder, shade: &mut MeshBuilder, trim: &mut MeshBuilder) {
    let p = VENT;
    shade.revolve(
        p,
        X,
        &[
            [0., 0.],
            [0., 0.0395],
            [0.002, 0.0395],
            [0.003, 0.0385],
            [0.003, 0.0348],
            [0.004, 0.0348],
            [0.004, 0.],
        ],
        64,
    );
    paint.revolve(
        p,
        X,
        &[
            [0.0029, 0.0385],
            [0.004, 0.0385],
            [0.005, 0.0374],
            [0.0058, 0.035],
            [0.0128, 0.03485],
            [0.0146, 0.0357],
            [0.016, 0.0356],
            [0.0168, 0.0348],
            [0.0168, 0.033],
            [0.0157, 0.0324],
            [0.005, 0.0324],
            [0.004, 0.0331],
            [0.0029, 0.0335],
            [0.0029, 0.0385],
        ],
        64,
    );
    paint.revolve(
        p,
        X,
        &[
            [0.0039, 0.],
            [0.0039, 0.0226],
            [0.006, 0.0268],
            [0.0098, 0.027],
            [0.012, 0.0262],
            [0.0158, 0.0228],
            [0.019, 0.018],
            [0.0218, 0.012],
            [0.0223, 0.007],
            [0.0227, 0.],
        ],
        56,
    );
    let radial = (Z + Y * 0.21).normalize();
    let across = X.cross(radial);
    let catch = p + radial * 0.0361 + X * 0.0158;
    trim.casting(catch, across * 0.0125, X * 0.0057, radial * 0.0013, 0.003);
    for sign in [-1., 1.] {
        trim.screw(
            catch + across * 0.008 * sign + radial * 0.0013,
            radial,
            0.00175,
            1.9 * sign,
        );
    }
}

// The arrow is visible independently in fig. 6 and the starboard
// exposure. Place the tail alongside the first line of the stencil.
fn arrow() -> MeshBuilder {
    let points = [
        [-0.0031, 0.009],
        [0.0031, 0.009],
        [0.0031, -0.002],
        [0.0061, -0.002],
        [0., -0.009],
        [-0.0061, -0.002],
        [-0.0031, -0.002],
    ];
    punched_plate(&points, 0.00010, &[]).placed(
        Vec3::new(FACE + 0.00010, 0.1792, 0.010),
        Quat::from_rotation_z(FRAC_PI_2),
    )
}
