//! The two fan scales are distinct in Z-4986. T.O. 01-75F-1,
//! fig. 5 identifies 11 and 12. Compare the scale and exposed pivot
//! in fig. 5 of the H/J instructions and fig. 26B in the Allison
//! manual. Estimate the indistinct numbers, current range and lower
//! cowl from a contemporary pattern. Neither hand has a live signal.
//! <https://stephentaylorhistorian.com/wp-content/uploads/2020/04/allison-v-1710-f-1943.pdf#page=34>
//! <https://i.ebayimg.com/images/g/DhEAAOSwxlJfFMdz/s-l1600.jpg>

use super::{BoxParts, MeshBuilder, P38MeshPrim, P38PartRole, Vec3, X, fixed, upper};
use crate::instrument_panel::COVER_GLASS;
use crate::mesh::Inside;

// Independent fits of the two outer rims in Z-4986. Keep the
// offset between their axes on the same sloping sheet.
pub(super) const METERS: [(f32, f32, f32); 2] =
    [(0.26265, 0.0731, 0.03290), (0.337, 0.07475, 0.03114)];

pub(super) fn build(p: &mut BoxParts) -> Vec<P38MeshPrim> {
    let mut parts = Vec::with_capacity(3);
    let mut glass = MeshBuilder::new();
    let plane = upper();
    let n = plane.normal;
    for ((x, h, r), name) in METERS.into_iter().zip(["dc_volts", "dc_amps"]) {
        let c = plane.at(x, h);
        p.black.revolve(
            c,
            n,
            &[
                [0., r],
                [0.003, r],
                [0.005, r - 0.0005],
                [0.0065, r - 0.0014],
                [0.008, r - 0.003],
                [0.008, r - 0.005],
                [0.007, r - 0.0054],
                [0.0025, r - 0.0054],
                [0.0025, r - 0.0047],
                [-0.005, r - 0.0047],
                [-0.005, r - 0.00436],
                [0., r - 0.00436],
                [0., r],
            ],
            64,
        );
        p.rims.revolve(
            c,
            n,
            &[
                [0.0046, r - 0.00032],
                [0.00485, r - 0.00016],
                [0.00536, r - 0.00022],
                [0.00680, r - 0.00119],
                [0.00734, r - 0.00192],
                [0.00740, r - 0.00212],
                [0.00718, r - 0.00214],
                [0.00646, r - 0.0014],
                [0.00496, r - 0.00050],
                [0.0046, r - 0.00032],
            ],
            64,
        );
        let mut sheet = MeshBuilder::new();
        sheet.tube(c, c + n * 0.0024, r - 0.005, r - 0.005, 64);
        parts.push(super::printed(name, c, r - 0.005, sheet));
        for sign in [-1., 1.] {
            p.tin.screw(
                c + X * sign * (r - 0.0037) + n * 0.008,
                n,
                0.00115,
                1.01 * sign,
            );
        }
        glass.revolve(
            c,
            n,
            &[
                [0.0051, 0.],
                [0.00505, r * 0.43],
                [0.0048, r - 0.00555],
                [0.0062, r - 0.00555],
                [0.00645, r * 0.43],
                [0.0065, 0.],
            ],
            64,
        );
    }
    let [(x1, h1, _), (x2, h2, _)] = METERS;
    voltmeter(p, plane.at(x1, h1));
    ammeter(p, plane.at(x2, h2));
    let mut prim = fixed(
        "/P38g/CockpitInterior/SwitchBoxes/CoverGlass",
        P38PartRole::CabinInterior,
        COVER_GLASS,
        glass,
    );
    prim.double_sided = true;
    parts.push(prim);
    parts
}
fn needle(ink: &mut MeshBuilder, c: Vec3, angle: f32, length: f32) {
    let plane = upper();
    let n = plane.normal;
    let (s, t) = angle.to_radians().sin_cos();
    let d = plane.up * t + X * s;
    let side = d.cross(n);
    let row = |l, w| {
        let tip = c + d * l;
        let v = n * 0.000122;
        vec![
            tip + side * w + v,
            tip - side * w + v,
            tip - side * w - v,
            tip + side * w - v,
        ]
    };
    let layers = [
        row(0., 0.00073),
        row(length * 0.71, 0.00061),
        row(length * 0.93, 0.00052),
        row(length, 0.00029),
    ];
    ink.loft(&layers, true, Inside::Axis);
}

fn voltmeter(p: &mut BoxParts, c: Vec3) {
    let plane = upper();
    let n = plane.normal;
    let pivot = c - X * 0.00055 - plane.up * 0.0217;
    // The voltmeter exposes its zero adjuster, with two smaller fasteners either side of the boss.
    p.tin.revolve(
        pivot,
        n,
        &[
            [0.0024, 0.],
            [0.0024, 0.00435],
            [0.00284, 0.00435],
            [0.00307, 0.00395],
            [0.00307, 0.00264],
            [0.00382, 0.00264],
            [0.0041, 0.00212],
            [0.0041, 0.],
        ],
        24,
    );
    p.rubber.screw(pivot + n * 0.0041, n, 0.00128, 0.72);
    for sign in [-1., 1.] {
        let at = pivot + X * (0.00943 * sign) + plane.up * 0.0028;
        p.tin
            .tube(at + n * 0.0024, at + n * 0.00305, 0.00241, 0.00241, 20);
        p.rubber.screw(at + n * 0.00305, n, 0.00179, -sign);
    }
    needle(&mut p.lettering, pivot + n * 0.00346, -48., 0.03306);
}

fn ammeter(p: &mut BoxParts, c: Vec3) {
    let plane = upper();
    let n = plane.normal;
    let v = plane.up;
    let pivot = c + X * 0.0007 - v * 0.017;
    p.tin
        .tube(pivot + n * 0.0024, pivot + n * 0.00314, 0.0023, 0.0023, 20);
    needle(&mut p.lettering, pivot + n * 0.00311, -33.15, 0.03153);
    // A pressed cowl follows the glass round the bottom quadrant,
    // rising in the centre to hide the pivot and the heel of the hand.
    let mut rows = Vec::new();
    for i in -27..=27 {
        let t = i as f32 / 27.;
        let x = 0.02021 * t;
        let top = -0.01545 + 0.0086 * (-(x / 0.0086).powi(2)).exp() + 0.00167 * t.powi(8);
        let bottom = -(0.02538_f32.powi(2) - x * x).sqrt();
        let pt = |y, d| c + X * x + v * y + n * d;
        rows.push(vec![
            pt(top, 0.00351),
            pt(top, 0.00398),
            pt(bottom, 0.00398),
            pt(bottom, 0.00351),
        ]);
    }
    p.black.loft(&rows, true, Inside::Axis);
    for side in [-1., 1.] {
        let at = c + X * (side * 0.0139) - v * 0.01228;
        p.tin.screw(at + n * 0.0024, n, 0.00167, 0.08 * side);
    }
    let adjust = c - v * 0.0172 + n * 0.00398;
    p.rubber
        .tube(adjust, adjust + n * 0.00020, 0.0031, 0.00305, 22);
    p.black.screw(adjust + n * 0.00020, n, 0.00120, 0.35);
}
