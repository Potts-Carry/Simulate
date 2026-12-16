//! The lamp end swings about the ball. Let the drop twist about its
//! own chord and the short return turn at the eye. Both pieces meet
//! at the moving ferrule plus DROP. The bottom eye stays on the sill.

#[cfg(test)]
mod tests;

use super::{
    END, GRIP_BLACK, Lamp, P38MeshPrim, PATH, PIVOT, SWING, Vec3, control, joint, mat, turn,
};
use crate::mesh::{MeshBuilder, fair_curve};

const DROP: Vec3 = Vec3::new(-0.08576, -0.05742, -0.13846);

fn return_path(anchor: Vec3, bend: Vec3) -> Vec<Vec3> {
    fair_curve(
        &[
            bend,
            bend + Vec3::new(-0.0056, -0.0048, 0.0009),
            bend + Vec3::new(-0.0096, -0.0075, 0.0066),
            anchor - Vec3::new(0.0104, 0.013, 0.0135),
            anchor - Vec3::new(0.0042, 0.006, 0.0059),
            anchor,
        ],
        7,
    )
}

fn eye() -> Vec3 {
    PIVOT - SWING.normalize() * 0.054 + DROP
}

fn terminal(l: &mut Lamp, anchor: Vec3) {
    let base = Vec3::new(-0.407, 0.281, 0.312);
    let axis = (anchor - base).normalize();
    l.seat.tube(anchor, base, 0.005, 0.008, 18);
    l.seat.revolve(
        anchor,
        axis,
        &[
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

pub(super) fn prims(l: &mut Lamp) -> [P38MeshPrim; 3] {
    let ferrule = END - l.axis * 0.012;
    let mut neck = MeshBuilder::new();
    neck.revolve(
        END,
        -l.axis,
        &[
            [0.004, 0.0045],
            [0.005, 0.0047],
            [0.010, 0.0041],
            [0.012, 0.0037],
            [0.012, 0.],
        ],
        20,
    );
    neck.ellipsoid(ferrule, Vec3::splat(0.0038), 16, 10);
    let drop = [
        ferrule,
        ferrule + Vec3::new(0.00142, 0.00480, -0.02379),
        ferrule + Vec3::new(-0.00131, 0.00476, -0.05038),
        ferrule + Vec3::new(-0.00906, 0.00135, -0.07791),
        ferrule + Vec3::new(-0.01960, -0.00257, -0.10345),
        ferrule + Vec3::new(-0.02854, -0.00896, -0.12473),
        ferrule + Vec3::new(-0.04364, -0.02266, -0.13412),
        ferrule + Vec3::new(-0.06388, -0.03895, -0.13755),
        ferrule + DROP,
    ];
    let mut wire = MeshBuilder::new();
    wire.conduit(&fair_curve(&drop, 6), 0.00355, 16);
    // Translating the swing axis by the same vector as the drop
    // gives a rigid link between the two ends of the loop.
    let anchor = eye();
    terminal(l, anchor);
    let bend = ferrule + DROP;
    let mut coil = MeshBuilder::new();
    coil.conduit(&return_path(anchor, bend), 0.00355, 16);
    coil.ellipsoid(bend, Vec3::splat(0.00357), 16, 10);
    let cord = mat([0.34, 0.293, 0.219], 0., 0.61);
    let twist = turn(
        "map_light_aim",
        anchor,
        (bend - anchor).normalize(),
        1.31,
        0.,
    );
    [
        control(
            &format!("{PATH}/Gland"),
            GRIP_BLACK,
            neck,
            &[joint(PIVOT, 1.)],
        ),
        control(
            &format!("{PATH}/Cable"),
            cord,
            wire,
            &[
                joint(PIVOT, 1.),
                joint(ferrule, -1.),
                turn("map_light_aim", ferrule, DROP.normalize(), -0.352934, 0.),
            ],
        ),
        control(
            &format!("{PATH}/Loop"),
            cord,
            coil,
            &[joint(anchor, 1.), twist],
        ),
    ]
}
