//! Crown reinforcement. At the depth of the inner flange, the
//! bolt centres in A-75699 suggest about 38 mm between holes
//! and 63 mm between rows. The transfer to the
//! early roof and the shape of the leaves around the pin are estimates.

use super::super::PIN_OFFSET;
use super::{MeshBuilder, Section, Vec3, section};

fn plate(k: &Section, s: f32) -> Vec<Vec3> {
    let corner = (4. - (s - 1.4).min(119. - s)).max(0.);
    let notch = 2.6 * (1. - (s - 35.).abs() / 3.).max(0.);
    let back = -6.4 + corner * 0.68 + notch;
    let front = 71.2 - corner * 0.68;
    k.row([
        (back, 3.16),
        (back + 0.54, 2.32),
        (10.75, 2.32),
        (13.8, 0.37),
        (front - 0.65, 0.37),
        (front, 0.92),
        (front, 1.9),
        (front - 0.5, 2.59),
        (14.7, 2.59),
        (11.5, 4.56),
        (back + 0.63, 4.56),
        (back, 3.92),
    ])
}

fn leaf(k: &Section, side: f32, x: f32) -> Vec<Vec3> {
    let pin = Vec3::X * (side * x * 0.001);
    let shoulder = |d: f32, z: f32| pin + Vec3::new(0., d, z) * 0.001;
    vec![
        shoulder(3., -3.),
        shoulder(7., -3.6),
        k.at(-6.2, 4.95),
        k.at(-4.5, 4.38),
        k.at(8.3, 4.38),
        k.at(9., 4.9),
        k.at(9., 5.9),
        k.at(8.27, 6.7),
        k.at(-1.25, 7.02),
        k.at(-7., 9.),
        shoulder(7., 1.26),
        shoulder(3., 1.76),
    ]
}

fn backing(k: &Section, s: f32) -> Vec<Vec3> {
    let corner = (5. - (s - 1.4).min(119. - s)).max(0.);
    let back = -8.35 + 0.74 * corner;
    let front = 71.2 - 0.71 * corner;
    // The arch is a transverse extrusion. The return wraps below
    // the web in that plane, then runs up the pitch of the pane.
    let at = |d, h| k.point + (Vec3::Y * d + k.out * h) * 0.001;
    vec![
        at(back, -17.05),
        at(back + 0.52, -16.4),
        at(8.07, -16.4),
        at(9.28, -15.06),
        k.at(9.28, -1.36),
        k.at(9.98, -0.53),
        k.at(front - 0.7, -0.53),
        k.at(front, -1.02),
        k.at(front, -2.1),
        k.at(front - 0.56, -2.73),
        k.at(12.73, -2.73),
        k.at(11.56, -3.95),
        at(11.56, -16.28),
        at(9.37, -18.73),
        at(back + 0.73, -18.73),
        at(back, -18.02),
    ]
}

fn studs(screws: &mut MeshBuilder, k: &Section, s: f32) {
    let n = k
        .out
        .reject_from_normalized(k.forward.normalize())
        .normalize_or(k.out);
    let h = if (50.0..65.0).contains(&s) {
        6.89
    } else {
        4.48
    };
    let turn = s * 0.185;
    screws.screw(k.at(0., h), n, 0.0043, turn);
    screws.screw(k.at(63., 2.53), n, 0.0043, -turn);
    screws.screw(k.at(63., -2.65), -n, 0.0044, 1.47 * turn);
    screws.screw(k.at(0., -18.65), -k.out, 0.00465, -1.86 * turn);
}

pub(super) fn build(skin: &mut MeshBuilder, screws: &mut MeshBuilder, path: &[Section], side: f32) {
    let Some(top) = path.last() else { return };
    let from_centre = |s| section(path, top.s - s);
    let span = [
        1.4, 2.6, 4.2, 6., 12., 18., 24., 30., 33., 35., 37., 42., 48., 54., 58., 60., 62., 64.,
        68., 74., 80., 86., 92., 98., 104., 110., 115., 117., 119.,
    ];
    for face in [plate, backing] {
        let rows = span
            .into_iter()
            .filter_map(|s| Some(face(&from_centre(s)?, s)))
            .collect::<Vec<_>>();
        skin.folded_channel(&rows);
    }
    let pin = Vec3::X * side * PIN_OFFSET;
    let dx = Vec3::X * 0.01;
    skin.tube(pin - dx, pin + dx, 0.008, 0.008, 28);
    let neck = [48., 50., 54., 58., 62., 65., 66.]
        .into_iter()
        .filter_map(|x| Some(leaf(&from_centre(x - 0.41)?, side, x)))
        .collect::<Vec<_>>();
    skin.folded_channel(&neck);
    for s in [19.05, 57.15, 95.25] {
        if let Some(k) = from_centre(s) {
            studs(screws, &k, s);
        }
    }
}
