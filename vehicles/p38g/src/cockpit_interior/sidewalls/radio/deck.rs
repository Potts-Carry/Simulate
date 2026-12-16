//! The deck is pierced underneath the knobs so the high curved keys
//! can cast shadows into the skirt. The far left port in the photograph
//! of the BC-602-B is open.

use super::{
    ACROSS, BUTTON, EDGE, FWD, INCH_M, LENGTH, LEVER, MeshBuilder, Radio, STRIP, UP, WIDTH, row,
};
use crate::mesh::plate::slotted_plate;
use glam::{Mat3, Quat, Vec3};

const RISE: f32 = INCH_M * 5. / 16.;
const DECK: f32 = 0.0021;
const PIVOT: f32 = BUTTON - 0.0018;
const BLADE: f32 = -0.0407;
const DIMMER: f32 = 0.051;

fn outline(u: f32, v: f32, c: f32) -> [[f32; 2]; 8] {
    [
        [u - c, v],
        [u, v - c],
        [u, -v + c],
        [u - c, -v],
        [-u + c, -v],
        [-u, -v + c],
        [-u, v - c],
        [-u + c, v],
    ]
}

pub(super) fn build(p: &mut Radio) {
    let rotation = Quat::from_mat3(&Mat3::from_cols(ACROSS, -UP, FWD)).normalize();
    let min = WIDTH * 0.5;
    let holes = [0, 1, 2, 3, 4].map(|i| ([BUTTON - min, row(i)], 0.00535));
    let head = slotted_plate(
        &outline(min, LENGTH * 0.5, 0.0018),
        DECK * 0.5,
        &holes,
        &[
            ([PIVOT - min, LEVER], [0.0085, 0.00255]),
            ([0.0102 - min, BLADE], [0.00081, 0.0077]),
        ],
    );
    p.deck = head.placed(EDGE + ACROSS * min - UP * (DECK * 0.5), rotation);
    indicators(p, rotation);
    buttons(p);
    selector(p);
}

fn buttons(p: &mut Radio) {
    for i in 0..5 {
        let a = EDGE + ACROSS * BUTTON + FWD * row(i);
        // Forward key projects less in both wing negatives.
        let end = if i == 0 { 0.009 } else { 0.0138 };
        p.resin.revolve(
            a,
            UP,
            &[
                [-0.0044, 0.],
                [-0.0044, 0.00484],
                [end - 0.002, 0.00484],
                [end - 0.00081, 0.00497],
                [end - 0.00031, 0.00478],
                [end, 0.00437],
                [end, 0.00392],
                [end - 0.00039, 0.00358],
                [end - 0.00057, 0.00277],
                [end - 0.00066, 0.],
            ],
            32,
        );
        p.black.revolve(
            a,
            UP,
            &[
                [-0.00025, 0.00594],
                [0.00042, 0.00588],
                [0.00057, 0.00548],
                [0.00015, 0.00521],
                [-0.00025, 0.00521],
                [-0.00025, 0.00594],
            ],
            26,
        );
    }
    for along in [0.063, -0.042] {
        p.metal
            .screw(EDGE + FWD * along + ACROSS * 0.025, UP, 0.0029, along * 25.);
    }
    for pair in [0, 3] {
        let a = EDGE + ACROSS * BUTTON + FWD * ((row(pair) + row(pair + 1)) * 0.5);
        p.grip.tube(a, a + UP * 0.0007, 0.0027, 0.0026, 24);
    }
}

fn indicators(p: &mut Radio, rotation: Quat) {
    let a = EDGE + ACROSS * STRIP;
    let holes = [row(1), row(2), row(3), row(4), -0.054].map(|y| ([0., y], 0.00397));
    let plate = slotted_plate(
        &outline(INCH_M * 11. / 32., 0.0665, 0.0016),
        RISE * 0.5,
        &holes,
        &[([0., DIMMER], [0.0008, 0.0084])],
    );
    p.strip = plate.placed(a + UP * (RISE * 0.5), rotation);
    for y in [row(1), row(2), row(3), row(4)] {
        p.lenses.revolve(
            a + FWD * y,
            UP,
            &[
                [0., 0.],
                [0., 0.00358],
                [RISE + 0.00018, 0.00358],
                [RISE + 0.00056, 0.00332],
                [RISE + 0.00065, 0.00272],
                [RISE + 0.00071, 0.],
            ],
            28,
        );
    }
    tab(&mut p.brass, a + FWD * DIMMER, RISE, -1.);
    tab(&mut p.brass, EDGE + ACROSS * 0.0102 + FWD * BLADE, 0., 1.);
}

fn tab(brass: &mut MeshBuilder, p: Vec3, height: f32, lean: f32) {
    let a = p - FWD * lean * 0.003;
    let base = if height > 0. { -0.00005 } else { -0.00415 };
    let blade = [
        (-0.0028, base),
        (0.0028, base),
        (0.0028, height + 0.002),
        (0.0022, height + 0.0046),
        (-0.0032, height + 0.0054),
        (-0.0037, height + 0.0048),
        (-0.0028, height + 0.001),
    ];
    let sheet = [-0.00057, 0.00057].map(|x| {
        blade
            .iter()
            .map(|&(y, z)| a + ACROSS * x + FWD * (y * lean) + UP * z)
            .collect()
    });
    brass.folded_channel(&sheet);
}

fn selector(p: &mut Radio) {
    let a = EDGE + FWD * LEVER + ACROSS * PIVOT;
    let dir = (UP * 0.83147 + ACROSS * 0.55557).normalize();
    p.brass.casting(
        a - UP * 0.00085,
        ACROSS * 0.0078,
        FWD * 0.00217,
        UP * 0.0034,
        0.0014,
    );
    p.brass
        .tube(a - UP * 0.001, a + dir * 0.009, 0.00218, 0.002, 18);
    let r = INCH_M * 3. / 16.;
    p.grip.revolve(
        a,
        dir,
        &[
            [0.0068, 0.],
            [0.0068, 0.0042],
            [0.0073, 0.00472],
            [0.009, 0.0048],
            [0.009, 0.00448],
            [0.01, 0.00448],
            [0.01, r],
            [0.032, r],
            [0.034, 0.00462],
            [0.03535, 0.00431],
            [0.0366, 0.00347],
            [0.0374, 0.00249],
            [0.0379, 0.00126],
            [0.0381, 0.],
        ],
        32,
    );
}
