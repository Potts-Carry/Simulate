//! The two straps follow the outside of the winding light. The open
//! G cockpit shows only the header. The diagonal runs and fastenings
//! are inferred from Joe Youngerman's pair of canopy close-ups and
//! the starboard window of 42-67079. See also Kinzey, P-38 Lightning
//! in Detail & Scale, Part 1, on bracing from the F onward.

use crate::canopy::{SASH_EDGE, SIDE_STEPS, side_light};
use crate::drawing::{INCH_M, fs_to_y};
use crate::mesh::MeshBuilder;
use glam::Vec3;
use std::f32::consts::FRAC_PI_2;

const CROSS: f32 = fs_to_y(140.);
const ABOVE_SILL: f32 = 0.150;
const PITCH: f32 = 3.25 * INCH_M;
const HALF: f32 = 0.375 * INCH_M;
const BASE: f32 = 0.00012;
const THICKNESS: f32 = 0.00123;

struct Station {
    front: f32,
    height: f32,
    arc: [Vec3; SIDE_STEPS + 1],
}

impl Station {
    fn at(front: f32, side: f32) -> Self {
        let (a, b) = if side > 0. {
            (SASH_EDGE, FRAC_PI_2)
        } else {
            (-FRAC_PI_2, -SASH_EDGE)
        };
        let arc =
            std::array::from_fn(|i| side_light(front, a + (b - a) * i as f32 / SIDE_STEPS as f32));
        let height = arc.array_windows::<2>().map(|&[p, q]| p.distance(q)).sum();
        Self { front, height, arc }
    }
}

struct Cut<'a> {
    fore: &'a Station,
    aft: &'a Station,
    along: f32,
    side: f32,
    height: f32,
}

impl Cut<'_> {
    // A bilinear patch misses the actual split at a change of section.
    // Interpolate in the triangle struck by this point on the glass.
    fn sample(&self, h: f32) -> Vec3 {
        let v = h / self.height;
        let down = if self.side > 0. { 1. - v } else { v };
        let row = down.clamp(0., 1.) * SIDE_STEPS as f32;
        let k = (row.floor() as usize).min(SIDE_STEPS - 1);
        let t = row - k as f32;
        let pair = |s: &Station| {
            s.arc
                .array_windows::<2>()
                .nth(k)
                .copied()
                .unwrap_or_default()
        };
        let [a, b] = pair(self.fore);
        let [c, d] = pair(self.aft);
        let u = self.along;
        if t < u {
            a + (c - a) * u + (d - c) * t
        } else {
            a + (d - b) * u + (b - a) * t
        }
    }

    fn normal(&self, h: f32) -> Vec3 {
        let tangent = self.sample(h + 0.0005) - self.sample(h - 0.0005);
        self.side * Vec3::Y.cross(tangent).normalize_or(Vec3::X)
    }

    fn offset(&self, h: f32, d: f32) -> Vec3 {
        self.sample(h) + self.normal(h) * d
    }
}

struct Strap {
    slope: f32,
    limits: [f32; 2],
    indices: std::ops::RangeInclusive<i32>,
}

impl Strap {
    fn height(&self, y: f32) -> f32 {
        ABOVE_SILL + self.slope * (y - CROSS)
    }

    fn base(&self, y: f32) -> f32 {
        if self.slope < 0. {
            return BASE;
        }
        // A shallow joggle bridges the other blade. The two diagonal
        // edges overlap for about 17 mm on either side of the stud.
        let t = ((0.037 - (y - CROSS).abs()) / 0.0175).clamp(0., 1.);
        BASE + (THICKNESS + 0.00012) * t * t * (3. - 2. * t)
    }

    fn edges(&self, cut: &Cut<'_>, y: f32) -> (f32, f32) {
        // Cut parallel to the fuselage datum. Correct the width for
        // the oblique section and trim the ends to the two lips.
        let half = HALF * self.slope.hypot(1.);
        let h = self.height(y);
        ((h - half).max(0.0024), (h + half).min(cut.height - 0.0432))
    }
}

#[derive(Default)]
pub(super) struct Bracing {
    pub(super) straps: MeshBuilder,
    pub(super) liners: MeshBuilder,
    pub(super) heads: MeshBuilder,
}

pub(super) fn form(side: f32) -> Bracing {
    let stations = super::stations()
        .map(|y| Station::at(y, side))
        .collect::<Vec<_>>();
    let mut mesh = Bracing::default();
    let cross = [
        Strap {
            slope: -0.75,
            limits: [-0.293, 0.203],
            indices: -3..=2,
        },
        Strap {
            slope: 0.656,
            limits: [-244. / 1000., 318. / 1000.],
            indices: -2..=3,
        },
    ];
    for strip in &cross {
        mesh.build(&stations, side, strip);
    }
    mesh
}

fn cut(stations: &[Station], side: f32, y: f32) -> Option<Cut<'_>> {
    let [fore, aft] = stations
        .array_windows::<2>()
        .find(|[a, b]| (b.front..=a.front).contains(&y))?;
    let along = (fore.front - y) / (fore.front - aft.front);
    let height = fore.height + (aft.height - fore.height) * along;
    Some(Cut {
        fore,
        aft,
        along,
        side,
        height,
    })
}

impl Bracing {
    fn build(&mut self, stations: &[Station], side: f32, strap: &Strap) {
        let [lo, hi] = strap.limits;
        let mut breaks = vec![lo, hi];
        for s in stations {
            if (lo + 0.001..hi - 0.001).contains(&s.front) {
                breaks.push(s.front);
            }
        }
        breaks.sort_by(f32::total_cmp);
        let mut outside = Vec::new();
        let mut underside = Vec::new();
        let mut section = |y| {
            let Some(at) = cut(stations, side, y) else {
                return;
            };
            let (a, b) = strap.edges(&at, y);
            let m = 0.5 * (a + b);
            let d = strap.base(y);
            // Ease the longitudinal edges at the taper, retaining the
            // small crown of the strip even at the clipped ends.
            let crown = if y == lo || y == hi { 0.000075 } else { 0. };
            let e = d + THICKNESS;
            let stock = d + 0.00044;
            let row = |ring: &[(f32, f32)]| ring.iter().map(|&(h, z)| at.offset(h, z)).collect();
            outside.push(row(&[
                (a, stock - 0.00005),
                (m, stock - 0.00005 - crown),
                (b, stock - 0.00005),
                (b, e - 0.00031),
                (b - 0.00034, e),
                (m, e + crown),
                (a + 0.00034, e),
                (a, e - 0.00031),
            ]));
            underside.push(row(&[
                (a + 0.00012, d),
                (m, d - crown),
                (b - 0.00012, d),
                (b - 0.00012, stock),
                (m, stock + crown),
                (a + 0.00012, stock),
            ]));
        };
        for &[a, b] in breaks.array_windows::<2>() {
            let steps = ((b - a) / 0.0032).ceil() as u32;
            for i in 0..steps {
                section(a + (b - a) * (i as f32 / steps as f32));
            }
        }
        section(hi);
        self.straps.folded_channel(&outside);
        self.liners.folded_channel(&underside);
        self.fasteners(stations, side, strap);
    }

    fn fasteners(&mut self, stations: &[Station], side: f32, strap: &Strap) {
        for i in strap.indices.clone() {
            if i == 0 && strap.slope < 0. {
                continue;
            }
            let y = CROSS + i as f32 * PITCH;
            let Some(at) = cut(stations, side, y) else {
                continue;
            };
            let h = strap.height(y);
            let n = at.normal(h);
            let top = at.offset(h, strap.base(y) + THICKNESS);
            let r = if i == 0 { 0.0039 } else { 0.00312 };
            self.heads.revolve(
                top,
                n,
                &[
                    [-0.00022, 0.],
                    [-0.00022, r],
                    [0.00017, r],
                    [0.00048, r * 0.82],
                    [0.00075, r * 0.47],
                    [0.00082, 0.],
                ],
                20,
            );
            self.heads.revolve(
                at.sample(h),
                -n,
                &[
                    [-0.00025, 0.],
                    [-0.00025, r],
                    [0.00021, r],
                    [0.00046, r * 0.81],
                    [0.0005, r * 0.51],
                    [0.00081, r * 0.45],
                    [0.00086, 0.],
                ],
                16,
            );
        }
    }
}
