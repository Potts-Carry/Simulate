//! Four-sector lacquer plates. The printed bands and handle angles are
//! measured on fig. 9, with the fuel names from fig. 15. Fig. 10 is a
//! second view of the casting on the photographic variant.

use super::{P38Placard, PIVOTS, Shelf, Vec3, X, Y, Z};
use crate::mesh::Inside;
use std::f32::consts::TAU;

struct Tag {
    label: &'static str,
    text: &'static str,
    centre: Vec3,
    right: Vec3,
    up: Vec3,
}

fn tags(i: usize, a: Vec3) -> [Tag; 3] {
    let (name, text, front, rear) = if i == 0 {
        (
            "RightTankSelector",
            "R.H. TANK SELECTOR",
            "RightTankFront",
            "RightTankRear",
        )
    } else {
        (
            "LeftTankSelector",
            "L.H. TANK SELECTOR",
            "LeftTankFront",
            "LeftTankRear",
        )
    };
    [
        Tag {
            label: name,
            text,
            centre: a - Y * 0.0518,
            right: X * 0.040,
            up: Y * 0.0052,
        },
        Tag {
            label: front,
            text: "FRONT",
            centre: a + Y * 0.050,
            right: X * 0.0169,
            up: Y * 0.0054,
        },
        Tag {
            label: rear,
            text: "REAR",
            centre: a - X * 0.051,
            right: Y * 0.015,
            up: -X * 0.00535,
        },
    ]
}

pub(super) fn legends(plates: &mut Vec<P38Placard>) {
    for (i, a) in PIVOTS.into_iter().enumerate() {
        for tag in tags(i, a) {
            let width = tag.right.length();
            let margin = if width > 0.03 { 0.0067 } else { 0.0009 };
            plates.push(P38Placard {
                name: tag.label,
                text: tag.text,
                centre_m: (tag.centre + Z * 0.0009).to_array(),
                right_m: (tag.right * (1. - margin / width)).to_array(),
                up_m: (tag.up * 0.944).to_array(),
            });
        }
        let (main, reserve, off) = if i == 0 {
            ("RightMain", "RightReserve", "RightTankOff")
        } else {
            ("LeftMain", "LeftReserve", "LeftTankOff")
        };
        for (name, text, x, y, w) in [
            (main, "MAIN", -0.027, 0., 0.009),
            (reserve, "RESERVE", 0., 0.028, 0.0158),
            (off, "OFF", 0., -0.027, 0.008),
        ] {
            plates.push(P38Placard {
                name,
                text,
                centre_m: (a + X * x + Y * y + Z * 0.00114).to_array(),
                right_m: (X * w).to_array(),
                up_m: (Y * 0.0055).to_array(),
            });
        }
    }
}

pub(super) fn valves(s: &mut Shelf) {
    for (i, a) in PIVOTS.into_iter().enumerate() {
        s.underside.revolve(
            a,
            -Z,
            &[
                [0.0185, 0.],
                [0.0185, 0.0295],
                [0.021, 0.0295],
                [0.022, 0.026],
                [0.042, 0.0245],
                [0.048, 0.017],
                [0.048, 0.],
            ],
            44,
        );
        for tag in tags(i, a) {
            s.plate.casting(
                tag.centre + Z * 0.00038,
                tag.right,
                tag.up,
                Z * 0.00038,
                0.0021,
            );
            if tag.right.length() > 0.03 {
                for side in [-1., 1.] {
                    s.heads.screw(
                        tag.centre + X * 0.03636 * side + Z * 0.00076,
                        Z,
                        0.00195,
                        1.4 + side,
                    );
                }
            }
        }
        scale(s, a);
        grip(s, a, if i == 0 { X } else { -Y });
    }
}

fn scale(s: &mut Shelf, a: Vec3) {
    s.plate.revolve(
        a,
        Z,
        &[
            [0., 0.],
            [0., 0.04185],
            [0.00058, 0.04185],
            [0.00098, 0.04145],
            [0.00098, 0.0407],
            [0.00098, 0.],
        ],
        68,
    );
    for (u, v) in [(X, Y), (Y, -X), (-X, -Y), (-Y, X)] {
        let r = (u + v).normalize();
        s.scale.slab(
            a + r * 0.02605 + Z * 0.00109,
            r * 0.01515,
            Z.cross(r) * 0.00096,
            Z * 0.00011,
        );
    }
    s.collars.revolve(
        a,
        Z,
        &[
            [0.00098, 0.],
            [0.00098, 0.0118],
            [0.0027, 0.0118],
            [0.0039, 0.0101],
            [0.0042, 0.0084],
            [0.006, 0.0084],
            [0.0066, 0.0074],
            [0.012, 0.0074],
            [0.0135, 0.009],
            [0.0154, 0.009],
            [0.0154, 0.],
        ],
        36,
    );
}

// The wide end extends over the inboard edge. Each side of the web
// tapers separately into the shoulder of the hub.
fn grip(s: &mut Shelf, a: Vec3, d: Vec3) {
    let across = Z.cross(d);
    let at = |x: f32| a + d * (0.001 * x) + Z * 0.0217;
    let rows = [
        (-35_f32, 3.1, 2.5),
        (-33.5, 4.5, 3.1),
        (-29., 5.2, 3.55),
        (-16., 5.8, 4.2),
        (-10., 7.8, 5.2),
        (-5., 10.4, 6.1),
        (0., 11.2, 6.35),
        (6., 10.1, 6.15),
        (11., 7.45, 5.2),
        (17., 6.4, 4.8),
        (39., 7.3, 5.57),
        (47., 8.1, 6.25),
        (50., 8.35, 6.5),
        (51.2, 8.25, 6.4),
        (53., 7.6, 5.75),
        (54.8, 5.95, 4.7),
        (55.3, 4.9, 3.95),
    ]
    .map(|(x, w, h)| {
        (0..36)
            .map(|i| {
                let (sn, cs) = (TAU * i as f32 / 36.).sin_cos();
                let edge = |q: f32| q.signum() * q.abs().powf(0.62);
                let side = edge(cs);
                let relief = if sn > 0. {
                    let t = ((x - 9.) / 7.).clamp(0., 1.) * ((53. - x) / 5.).clamp(0., 1.);
                    3.85 * t * (1. - 2.1 * side * side).max(0.).powi(2)
                } else {
                    0.
                };
                at(x) + (across * (w * side) + Z * (h * edge(sn) - relief)) * 0.001
            })
            .collect::<Vec<_>>()
    });
    s.cast.loft(&rows, false, Inside::Axis);
    if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
        s.cast.cast_face(first, at(-35.), -d);
        s.cast.cast_face(last, at(55.3), d);
    }
    boss(s, a);
}

// The head is a few pixels forward of the web in both positions.
// Its height and eccentricity trade off in this one exposure.
fn boss(s: &mut Shelf, a: Vec3) {
    let rings = [
        (26., 9.5, 0.),
        (27.9, 9.5, 0.),
        (29.75, 8.9, 0.7),
        (30.5, 7.5, 1.6),
        (30.7, 6.6, 2.3),
    ]
    .map(|(z, r, f)| {
        (0..32)
            .map(|i| {
                let (sn, cs) = (TAU * i as f32 / 32.).sin_cos();
                a + (X * r * cs + Y * (r * sn + f) + Z * z) * 0.001
            })
            .collect::<Vec<_>>()
    });
    s.collars.loft(&rings, true, Inside::Winding);
    let cap = a + Y * 0.0063;
    s.heads.revolve(
        cap,
        Z,
        &[
            [0.0307, 0.],
            [0.0307, 0.0048],
            [0.034, 0.0048],
            [0.0355, 0.0041],
            [0.036, 0.003],
            [0.036, 0.],
        ],
        24,
    );
}
