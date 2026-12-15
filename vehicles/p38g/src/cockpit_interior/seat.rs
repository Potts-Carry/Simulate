//! Formed sheet pan and belt anchors in the foreground of Lockheed's
//! wing photographs. The profile is estimated against the wheel. The
//! contract fixes the pan/back intersection and back inclination.

use glam::Vec3;

use crate::cockpit_controls::polyline;
use crate::cockpit_reservation::CockpitInteriorContract;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::COCKPIT_GREEN;

const WIDTH: f32 = 0.216;
const DEPTH: f32 = 0.365;

pub(super) fn bucket(c: &CockpitInteriorContract) -> Vec<P38MeshPrim> {
    let base = Vec3::from_array(c.seat_reference_point_m);
    let lean = c.seat_back_recline_deg.to_radians().tan();
    let mut shell = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    let mut webbing = MeshBuilder::new();
    let mut piping = MeshBuilder::new();

    let rows = profile(base, lean);
    shell.loft_open(&rows, Inside::Point(base - Vec3::Y - Vec3::Z));
    if let (Some(top), Some(front)) = (rows.first(), rows.last()) {
        polyline(&mut piping, top, 0.006, 10);
        polyline(&mut piping, front, 0.006, 10);
    }
    for side in [-1.0, 1.0] {
        let edge: Vec<_> = rows
            .iter()
            .filter_map(|row| if side < 0.0 { row.first() } else { row.last() })
            .copied()
            .collect();
        sidewall(&mut shell, &mut piping, &edge, base, side);
        anchors(&mut hardware, &mut webbing, base, side);
        let runner = base + Vec3::new(0.15 * side, 0.0, -0.035);
        hardware.cuboid(
            runner - Vec3::new(0.012, 0.0, 0.021),
            runner + Vec3::new(0.012, 0.31, 0.008),
        );
        for dy in [0.04, 0.24] {
            let at = base + Vec3::new(side * WIDTH, dy, 0.040);
            hardware.ellipsoid(at, Vec3::new(0.003, 0.005, 0.005), 12, 6);
            let high = runner + Vec3::Y * dy;
            let foot = Vec3::new(high.x, high.y, c.floor_z_m[1]);
            hardware.tube(foot, high, 0.015, 0.012, 10);
        }
    }
    let make = |name: &str, m, mesh| {
        fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::CabinInterior,
            m,
            mesh,
        )
    };
    let plate = pan_plate(base, &mut hardware);
    let mut seat = make("BucketSeat", COCKPIT_GREEN, shell);
    seat.double_sided = true;
    vec![
        seat,
        make(
            "BucketSeat/PanPlate",
            mat([0.023, 0.027, 0.019], 0.36, 0.43),
            plate,
        ),
        make("Headrest", mat([0.063, 0.037, 0.019], 0.0, 0.58), pad(c)),
        make(
            "BucketSeat/RolledEdge",
            mat([0.135, 0.154, 0.097], 0.26, 0.47),
            piping,
        ),
        make(
            "BucketSeat/Hardware",
            mat([0.29, 0.28, 0.24], 0.74, 0.38),
            hardware,
        ),
        make(
            "BucketSeat/Webbing",
            mat([0.125, 0.099, 0.053], 0.0, 0.88),
            webbing,
        ),
    ]
}

/// The bend is part of the same pressing as the floor of the seat.
fn profile(base: Vec3, lean: f32) -> Vec<Vec<Vec3>> {
    let back = [
        (0.54, 0.175),
        (0.526, 0.196),
        (0.44, WIDTH),
        (0.2, WIDTH),
        (0.045, WIDTH),
        (0.012, WIDTH),
    ]
    .map(|(z, w)| {
        (
            -lean * z + (0.045 - z).max(0.0_f32).powi(2) * 14.0,
            z,
            w,
            0.0,
        )
    });
    let pan = [
        (0.028, 0.0, 0.004),
        (0.06, -0.012, 0.022),
        (0.18, -0.017, 0.024),
        (0.30, -0.009, 0.024),
        (DEPTH, 0.023, 0.024),
    ]
    .map(|(y, z, rise)| (y, z, WIDTH, rise));
    back.into_iter()
        .chain(pan)
        .map(|(y, z, width, rise)| {
            [-1.0, -0.94, -0.8, -0.42, 0.0, 0.42, 0.8, 0.94, 1.0]
                .map(|u: f32| {
                    base + Vec3::new(width * u, y + 0.028 * u.powi(4), z + rise * u.powi(6))
                })
                .to_vec()
        })
        .collect()
}

/// Use the pan's actual edge as the lower seam, including the bend around the back.
fn sidewall(
    shell: &mut MeshBuilder,
    piping: &mut MeshBuilder,
    edge: &[Vec3],
    base: Vec3,
    side: f32,
) {
    let point = |y, z| base + Vec3::new(side * WIDTH, y, z);
    let rim = [
        point(0.005, 0.25),
        point(0.066, 0.18),
        point(0.14, 0.151),
        point(0.18, 0.145),
        point(0.235, 0.137),
        point(0.33, 0.123),
        point(DEPTH + 0.021, 0.09),
    ];
    let Some((back, curve)) = edge.split_at_checked(3) else {
        return;
    };
    let Some((&front, lower)) = curve.split_last() else {
        return;
    };
    let Some(&corner) = back.last() else {
        return;
    };
    let mut border = back.to_vec();
    border.extend(rim);
    border.push(front);
    polyline(piping, &border, 0.005, 10);
    // The side has a concave rim. Build a strip so no fan spans the cut-out.

    let inward = -side * Vec3::X;
    let mut previous = (corner, corner);
    for (&low, high) in lower.iter().zip(rim) {
        if previous.0 != previous.1 {
            shell.polygon(&[previous.0, previous.1, high], inward);
        }
        shell.polygon(&[previous.0, high, low], inward);
        previous = (low, high);
    }
    shell.polygon(&[previous.0, previous.1, front], inward);
}

/// The short lap straps lie against the bucket sides, clear of the seated pilot.
fn anchors(metal: &mut MeshBuilder, belts: &mut MeshBuilder, base: Vec3, side: f32) {
    let at = base + Vec3::new(side * (WIDTH - 0.009), 0.15, 0.10);
    metal.tube(at + side * Vec3::X * 0.012, at, 0.017, 0.017, 16);
    let hoop: Vec<_> = (0..=16)
        .map(|i| {
            let angle = std::f32::consts::PI * i as f32 / 16.0;
            at + Vec3::new(-side * 0.012, 0.044 * angle.cos(), 0.054 * angle.sin())
        })
        .collect();
    polyline(metal, &hoop, 0.004, 8);
    for end in [-1.0, 1.0] {
        metal.tube(
            at + Vec3::Y * 0.044 * end,
            at + Vec3::new(-side * 0.012, 0.044 * end, 0.0),
            0.006,
            0.006,
            8,
        );
    }
    metal.tube(at - Vec3::Y * 0.044, at + Vec3::Y * 0.044, 0.005, 0.005, 10);
    strap(metal, belts, at, side);
}

/// Padded headrest secured to the armour even when no pilot is drawn.
fn pad(c: &CockpitInteriorContract) -> MeshBuilder {
    let centre = Vec3::new(0.0, c.seat_armour_y_m, c.design_eyepoint_m[2] - 0.04);
    let mut pad = MeshBuilder::new();
    let rows: Vec<_> = [
        (0.0, 0.93),
        (0.012, 1.0),
        (0.055, 1.0),
        (0.069, 0.92),
        (0.075, 0.74),
    ]
    .map(|(y, scale)| {
        (0..36)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 36.0;
                let corner = |v: f32| v.signum() * v.abs().sqrt();
                centre
                    + Vec3::new(
                        0.10 * scale * corner(a.cos()),
                        y,
                        0.08 * scale * corner(a.sin()),
                    )
            })
            .collect()
    })
    .to_vec();
    pad.loft(&rows, true, Inside::Axis);
    pad
}

// The loose straps curl over the anchor bars and lie against the inside of
// the bucket. Their lay and the weave at the selvedge are visual estimates.
fn strap(metal: &mut MeshBuilder, belts: &mut MeshBuilder, at: Vec3, side: f32) {
    let inward = -side * Vec3::X;
    let rows = [
        (0.004, -0.030, 0.0),
        (0.003, 0.002, 0.0),
        (0.008, 0.009, 0.0),
        (0.016, 0.009, 0.0),
        (0.022, 0.003, 0.0),
        (0.025, -0.036, 0.002),
        (0.038, -0.070, 0.010),
        (0.050, -0.083, 0.019),
        (0.072, -0.090, 0.026),
        (0.089, -0.094, 0.032),
    ]
    .map(|(x, z, y)| at + inward * x + Vec3::new(0.0, y * side, z));
    let rings = rows
        .iter()
        .enumerate()
        .map(|(i, &pt)| {
            let a = rows.get(i.saturating_sub(1)).copied().unwrap_or(pt);
            let b = rows.get(i + 1).copied().unwrap_or(pt);
            let n = (b - a).cross(Vec3::Y).normalize();
            let edge = Vec3::Y * 0.026;
            let h = n * 0.00165;
            vec![pt - edge - h, pt - edge + h, pt + edge + h, pt + edge - h]
        })
        .collect::<Vec<_>>();
    belts.loft(&rings, true, Inside::Axis);
    for edge in [-1.0, 1.0] {
        polyline(belts, &rows.map(|p| p + Vec3::Y * 0.026 * edge), 0.0021, 8);
    }
    if let Some(&end) = rows.last() {
        let a = inward * 0.015;
        let b = Vec3::Y * 0.031;
        let frame = [
            end - a - b,
            end + a - b,
            end + a + b,
            end - a + b,
            end - a - b,
        ];
        polyline(metal, &frame, 0.003, 10);
        metal.tube(end - b, end + b, 0.0038, 0.0038, 12);
    }
}

/// The dark pressing and worn circular centre visible on the seat in Z-4972.
fn pan_plate(base: Vec3, metal: &mut MeshBuilder) -> MeshBuilder {
    let p = base + Vec3::new(0.0, 0.176, -0.010);
    let mut plate = MeshBuilder::new();
    let rings = [
        (0.0, -0.007),
        (0.0, 0.002),
        (0.003, 0.004),
        (0.006, 0.004),
        (0.009, 0.001),
    ]
    .map(|(inset, z)| {
        (0..64)
            .map(|i| {
                let t = std::f32::consts::TAU * i as f32 / 64.0;
                let corner = |v: f32| v.signum() * v.abs().powf(0.36);
                p + Vec3::new(
                    (0.121 - inset) * corner(t.cos()),
                    (0.091 - inset) * corner(t.sin()),
                    z,
                )
            })
            .collect()
    });
    plate.loft(&rings, true, Inside::Axis);
    metal.tube(p + 0.001 * Vec3::Z, p + 0.0016 * Vec3::Z, 0.033, 0.032, 48);
    for x in [-0.091, 0.091] {
        for y in [-0.058, 0.058] {
            let at = p + Vec3::new(x, y, 0.001);
            metal.ellipsoid(at, Vec3::new(0.0048, 0.0048, 0.0018), 12, 6);
            plate.slab(
                at + Vec3::Z * 0.0017,
                Vec3::X * 0.0029,
                Vec3::Y * 0.0005,
                Vec3::Z * 0.0002,
            );
        }
    }
    plate
}
