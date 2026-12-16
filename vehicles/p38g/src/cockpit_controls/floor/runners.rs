//! Pin, adjustment lock and sliding shoes. The hidden rails and their
//! supports are inferred. Their bearing bores clear the rods through
//! the full pedal stroke.

use super::{MeshBuilder, Vec3, X, Y, Z};

const OFFSET: f32 = 0.048;

pub(super) fn carriage(
    frame: &mut MeshBuilder,
    metal: &mut MeshBuilder,
    guides: &mut MeshBuilder,
    heel: Vec3,
    mount: Vec3,
    side: f32,
) {
    pin(metal, heel);
    lock(frame, metal, heel, X * side);
    for sign in [-1., 1.] {
        let arm = heel + X * (OFFSET * sign);
        let axis = mount.with_x(arm.x);
        let centre = axis.with_y(heel.y + 0.201);
        shoe(frame, metal, arm, centre);
        rail(guides, axis, sign);
    }
}

fn pin(metal: &mut MeshBuilder, heel: Vec3) {
    metal.revolve(
        heel,
        X,
        &[
            [-0.087, 0.],
            [-0.087, 0.006],
            [-0.084, 0.008],
            [-0.081, 0.008],
            [-0.080, 0.011],
            [-0.071, 0.011],
            [-0.069, 0.0086],
            [-0.065, 0.009],
            [0.065, 0.009],
            [0.069, 0.0086],
            [0.071, 0.011],
            [0.080, 0.011],
            [0.081, 0.008],
            [0.084, 0.008],
            [0.087, 0.006],
            [0.087, 0.],
        ],
        32,
    );
    for side in [-X, X] {
        let end = heel + side * 0.087;
        metal.screw(end, side, 0.0046, side.x * 0.73);
        metal.tube(end - side * 0.004, end - side * 0.001, 0.0086, 0.0086, 6);
    }
}

fn lock(frame: &mut MeshBuilder, metal: &mut MeshBuilder, heel: Vec3, side: Vec3) {
    let at = heel + side * 0.084;
    let u = Vec3::new(0., 0.19, 1.).normalize();
    let n = Vec3::X.cross(u);
    frame.casting(at - u * 0.012, u * 0.026, n * 0.009, side * 0.0045, 0.006);
    frame.revolve(
        at,
        side,
        &[
            [-0.012, 0.],
            [-0.012, 0.012],
            [-0.010, 0.013],
            [-0.006, 0.013],
            [-0.004, 0.012],
            [0.004, 0.012],
            [0.005, 0.013],
            [0.0095, 0.013],
            [0.011, 0.011],
            [0.011, 0.009],
            [0.010, 0.008],
            [0.010, 0.],
        ],
        32,
    );
    metal.tube(at + side * 0.0097, at + side * 0.0135, 0.0065, 0.0065, 6);
    frame.screw(at + side * 0.0135, side, 0.0037, side.x * 0.74);
    let link = at + n * 0.012;
    frame.tube(link + u * 0.006, link + u * 0.111, 0.0024, 0.0021, 12);
    for high in [0.012, 0.108] {
        frame.casting(
            at + u * high + n * 0.006,
            n * 0.009,
            u * 0.0032,
            side * 0.0026,
            0.003,
        );
        metal.screw(link + u * high - side * 0.0026, -side, 0.002, -0.19);
    }
    metal.tube(
        at - u * 0.029 - side * 0.0055,
        at - u * 0.029 + side * 0.0055,
        0.005,
        0.005,
        18,
    );
    metal.screw(at - u * 0.029 + side * 0.0055, side, 0.0038, side.x * 0.44);
    frame.revolve(
        at,
        u,
        &[
            [0.006, 0.],
            [0.006, 0.0065],
            [0.023, 0.0065],
            [0.025, 0.0054],
            [0.135, 0.0054],
            [0.137, 0.007],
            [0.15, 0.007],
            [0.1515, 0.0056],
            [0.1515, 0.],
        ],
        24,
    );
    metal.tube(at + u * 0.121, at + u * 0.126, 0.0062, 0.0062, 20);
    frame.screw(at + u * 0.1515, u, 0.0033, -0.127);
}

fn shoe(frame: &mut MeshBuilder, metal: &mut MeshBuilder, pin: Vec3, centre: Vec3) {
    let upper = centre + Z * 0.019;
    frame.casting(upper, Y * 0.043, X * 0.011, Z * 0.008, 0.005);
    let link = pin - Z * 0.013;
    frame.casting(link + Y * 0.085, Y * 0.088, Z * 0.0052, X * 0.0068, 0.004);
    frame.casting(link + Z * 0.006, Z * 0.012, Y * 0.006, X * 0.0064, 0.004);
    for offset in [-0.034, 0.034] {
        let root = upper + Y * offset;
        metal.screw(root + Z * 0.008, Z, 0.004, offset * 51.);
    }
    metal.revolve(
        centre,
        Y,
        &[
            [-0.049, 0.0074],
            [-0.049, 0.011],
            [-0.047, 0.013],
            [-0.041, 0.013],
            [-0.040, 0.0125],
            [0.040, 0.0125],
            [0.041, 0.013],
            [0.047, 0.013],
            [0.049, 0.011],
            [0.049, 0.0074],
            [-0.049, 0.0074],
        ],
        24,
    );
}

fn rail(guides: &mut MeshBuilder, axis: Vec3, sign: f32) {
    let aft = axis.with_y(0.817);
    let front = axis - Y * 0.014;
    guides.tube(aft, front, 0.0064, 0.0064, 24);
    // Keep both rails below the heel cranks. The aft saddles do not
    // surround the rod: the links pass over them at full travel.
    guides.casting(aft - Z * 0.009, X * 0.015, Y * 0.008, Z * 0.0074, 0.004);
    guides.casting(
        front - Z * 0.0025,
        X * 0.015,
        Z * 0.0139,
        Y * 0.01395,
        0.006,
    );
    guides.tube(front - Y * 0.014, front + Y * 0.002, 0.010, 0.010, 24);
    for hand in [-1., 1.] {
        guides.screw(
            front - Y * 0.01395 + X * hand * 0.011,
            -Y,
            0.0029,
            sign * hand,
        );
    }
}
