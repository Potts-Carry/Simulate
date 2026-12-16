//! The ferrule and three free spans follow the lamp. Twisting
//! each span about its chord leaves both ends on the main arc, so the
//! cable meets the return even between the photographed orientations.
//! The drop follows the silhouettes in -003 and Z-4986. The bend below
//! the quadrant and the concealed return to the eye are estimates.

#[cfg(test)]
mod tests;

use super::{
    END, GRIP_BLACK, Lamp, P38MeshPrim, PATH, PIVOT, SWING, Vec3, control, joint, mat, turn,
};
use crate::mesh::{MeshBuilder, fair_curve};

const DROP: Vec3 = Vec3::new(-0.10666, -0.05727, -0.14423);
const ELBOW: Vec3 = Vec3::new(-0.01934, -0.00023, -0.11494);
const TURN: Vec3 = Vec3::new(-0.06714, -0.07237, -0.15815);

fn return_path(anchor: Vec3, bend: Vec3) -> Vec<Vec3> {
    fair_curve(
        &[
            bend,
            bend + Vec3::new(-0.00370, -0.00204, 0.00623),
            bend + Vec3::new(-0.00452, -0.00219, 0.01372),
            anchor + Vec3::new(-0.01098, -0.00731, -0.00627),
            anchor + Vec3::new(-0.00619, -0.00402, -0.00148),
            anchor,
        ],
        7,
    )
}

fn eye() -> Vec3 {
    PIVOT - SWING.normalize() * 0.0590 + DROP
}

fn terminal(l: &mut Lamp, anchor: Vec3) {
    let foot =
        crate::canopy_frames::inner_sill_face(0.287, -1.) - Vec3::Z * 0.006 - Vec3::X * 0.0002;
    let base = foot + Vec3::X * 0.004;
    l.seat.tube(foot, base, 0.006, 0.006, 24);
    l.seat.ellipsoid(base, Vec3::splat(0.0054), 18, 10);
    let axis = (anchor - base).normalize();
    l.seat.tube(anchor, base, 0.0045, 0.005, 18);
    l.seat.revolve(
        anchor,
        axis,
        &[
            [-0.006, 0.],
            [-0.006, 0.006],
            [-0.004, 0.0077],
            [0., 0.0077],
            [0.002, 0.0055],
            [0.002, 0.],
        ],
        24,
    );
    l.seat.ellipsoid(anchor, Vec3::splat(0.005), 16, 10);
}

fn spans(ferrule: Vec3) -> [P38MeshPrim; 3] {
    let elbow = ferrule + ELBOW;
    let corner = ferrule + TURN;
    let bend = ferrule + DROP;
    let upper = [
        ferrule,
        ferrule + Vec3::new(0.00203, 0.00883, -0.02660),
        ferrule + Vec3::new(0.00074, 0.00601, -0.04366),
        ferrule + Vec3::new(-0.00361, 0.00131, -0.05884),
        ferrule + Vec3::new(-0.00901, -0.00106, -0.07496),
        ferrule + Vec3::new(-0.01349, -0.00114, -0.09306),
        elbow,
    ];
    let lower = [
        elbow,
        ferrule + Vec3::new(-0.01989, -0.00660, -0.14396),
        ferrule + Vec3::new(-0.01595, -0.01477, -0.16496),
        ferrule + Vec3::new(-0.02438, -0.02753, -0.17417),
        ferrule + Vec3::new(-0.04106, -0.04747, -0.16554),
        ferrule + Vec3::new(-0.05785, -0.06552, -0.15374),
        corner,
    ];
    let tail = [
        corner,
        ferrule + Vec3::new(-0.07983, -0.07435, -0.15970),
        bend,
    ];
    let lengths = [
        ("Cable", upper.as_slice(), ferrule, elbow, -0.151888),
        ("Return", lower.as_slice(), elbow, corner, -1.82753),
        ("Tail", tail.as_slice(), corner, bend, 0.602949),
    ];
    lengths.map(|(name, points, a, b, twist)| {
        let mut wire = MeshBuilder::new();
        wire.conduit(&fair_curve(points, 6), 0.00355, 16);
        wire.ellipsoid(b, Vec3::splat(0.00357), 16, 10);
        let about =
            |a: Vec3, b: Vec3, angle| turn("map_light_aim", a, (b - a).normalize(), angle, 0.);
        let mut joints = vec![
            joint(PIVOT, 1.),
            joint(ferrule, -1.),
            about(ferrule, bend, -0.358144),
        ];
        if a != ferrule {
            joints.push(about(elbow, bend, 1.423186));
        }
        joints.push(about(a, b, twist));
        control(&format!("{PATH}/{name}"), jacket(), wire, &joints)
    })
}

fn jacket() -> crate::mesh::P38Material {
    mat([0.031, 0.029, 0.026], 0.03, 0.31)
}

pub(super) fn prims(l: &mut Lamp) -> [P38MeshPrim; 5] {
    let ferrule = END - l.axis * 0.012;
    let mut neck = MeshBuilder::new();
    neck.revolve(
        END,
        -l.axis,
        &[
            [0.004, 0.],
            [0.004, 0.0045],
            [0.005, 0.0047],
            [0.010, 0.0041],
            [0.012, 0.0037],
            [0.012, 0.],
        ],
        20,
    );
    neck.ellipsoid(ferrule, Vec3::splat(0.0038), 16, 10);
    let [upper, lower, tail] = spans(ferrule);
    // Translating the swing axis by the same vector as the drop
    // gives a rigid link between the two ends of the loop.
    let anchor = eye();
    terminal(l, anchor);
    let bend = ferrule + DROP;
    let mut coil = MeshBuilder::new();
    coil.conduit(&return_path(anchor, bend), 0.00355, 16);
    let twist = turn(
        "map_light_aim",
        anchor,
        (bend - anchor).normalize(),
        3.83097,
        0.,
    );
    [
        control(
            &format!("{PATH}/Gland"),
            GRIP_BLACK,
            neck,
            &[joint(PIVOT, 1.)],
        ),
        upper,
        lower,
        tail,
        control(
            &format!("{PATH}/Loop"),
            jacket(),
            coil,
            &[joint(anchor, 1.), twist],
        ),
    ]
}
