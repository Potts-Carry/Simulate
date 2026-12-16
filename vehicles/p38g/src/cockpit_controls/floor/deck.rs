//! Removable footways above the wheel-well floor. The ends of the
//! adjustment levers and the two lines of bright heads constrain the
//! tread level. Their rows continue aft of each heel without a break.

use super::{HEEL, Vec3, X, Y, Z};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use std::f32::consts::PI;

pub(super) const LEVEL: f32 = HEEL.z - 0.0458;
const INBOARD: f32 = 0.096;
const OUTBOARD: f32 = 0.397;
const SILL: f32 = 0.980;
const FWD: f32 = 1.126;
const THICK: f32 = 0.0024;

struct Walk {
    cover: MeshBuilder,
    under: MeshBuilder,
    heads: MeshBuilder,
}

pub(super) fn prims() -> Vec<P38MeshPrim> {
    let mut walk = Walk {
        cover: MeshBuilder::new(),
        under: MeshBuilder::new(),
        heads: MeshBuilder::new(),
    };
    for side in [-1., 1.] {
        walk.sheet(side);
        walk.rivets(side);
        walk.stays(side);
    }
    walk.cover.casting(
        Vec3::new(0., 0.922, LEVEL - 0.0016),
        X * (INBOARD - 0.0003),
        Y * 0.203,
        Z * 0.0015,
        0.005,
    );
    let make = |suffix: &str, m, b| {
        fixed(
            &format!("/P38g/CockpitInterior/Footways{suffix}"),
            P38PartRole::CabinInterior,
            m,
            b,
        )
    };
    vec![
        make("", mat([0.135, 0.145, 0.112], 0.27, 0.53), walk.cover),
        make(
            "/Channels",
            mat([0.042, 0.049, 0.035], 0.25, 0.56),
            walk.under,
        ),
        make("/Rivets", mat([0.48, 0.46, 0.408], 0.72, 0.32), walk.heads),
    ]
}

impl Walk {
    fn sheet(&mut self, s: f32) {
        let point = |x, y| Vec3::new(x * s, y, LEVEL);
        // The seam beneath the pressure gauge runs across the port
        // footway at FS 124, aft of the cutout on the column side.
        let back = if s < 0. { 0.394 } else { 0.480 };
        // The inboard corner passes over the arch of the nose well.
        let mut edge = vec![
            point(INBOARD, if s < 0. { 0.464 } else { 0.480 }),
            point(INBOARD, SILL),
        ];
        edge.extend([point(OUTBOARD, SILL), point(OUTBOARD, back)]);
        if s < 0. {
            edge.extend([
                point(0.172, back),
                point(0.166, back + 0.002),
                point(0.102, 0.455),
            ]);
        }
        if s > 0. {
            // Leave the bellows free to follow the whole pitch stroke.
            for i in 0..=24 {
                let a = PI * i as f32 / 24.;
                edge.push(point(0.260 + 0.089 * a.cos(), 0.48 + 0.114 * a.sin()));
            }
        }
        self.cover
            .folded_channel(&[edge.iter().map(|&p| p - Z * THICK).collect(), edge]);
        let w = (OUTBOARD - INBOARD) * 0.5;
        let center = point(INBOARD + w, (FWD + SILL) * 0.5);
        self.cover.casting(
            center - Z * (THICK * 0.5),
            X * w,
            Y * ((FWD - SILL) * 0.5 - 0.0004),
            Z * (THICK * 0.5),
            0.004,
        );
    }

    fn rivets(&mut self, s: f32) {
        let mut head = |x: f32, y: f32, r: f32| {
            let p = Vec3::new(s * x, y, LEVEL);
            self.heads.revolve(
                p,
                Z,
                &[
                    [-0.00035, 0.],
                    [-0.00035, r],
                    [0.00034, r],
                    [0.00085, r * 0.78],
                    [0.0011, r * 0.44],
                    [0.00112, 0.],
                ],
                12,
            );
        };
        if s < 0. {
            for x in [0.186, 0.245] {
                head(x, 0.411, 0.0033);
            }
        }
        for j in 0..13 {
            head(0.2795, 0.607 + 0.02325 * j as f32, 0.0035);
        }
        for j in 0..11 {
            let y = 0.616 + 0.034 * j as f32;
            head(0.327, y, 0.0027);
            head(0.107, y, 0.0027);
        }
        for x in [0.11, 0.204, 0.307, 0.385] {
            for y in [0.966, 0.994, 1.11] {
                let p = Vec3::new(x * s, y, LEVEL);
                self.heads.screw(p, Z, 0.0033, x * 13. + y * 7.);
            }
        }
    }

    fn stays(&mut self, s: f32) {
        for x in [0.106, 0.382] {
            let p = Vec3::new(x * s, 0.803, LEVEL);
            self.under
                .casting(p - Z * 0.012, Y * 0.32, Z * 0.010, X * 0.0016, 0.004);
            for y in [0.58, 0.967, 1.094] {
                let post = p.with_y(y);
                self.under
                    .casting(post - Z * 0.041, Y * 0.016, X * 0.007, Z * 0.038, 0.003);
            }
        }
    }
}
