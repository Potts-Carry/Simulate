//! Formed sheet pan and belt anchors in the foreground of Lockheed's
//! wing photographs. The profile is estimated against the wheel. The
//! contract fixes the pan/back intersection and back inclination.

use glam::Vec3;

mod harness;
mod pressing;
use crate::cockpit_reservation::CockpitInteriorContract;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::COCKPIT_GREEN;

const WIDTH: f32 = 0.225;
const DEPTH: f32 = 0.321;

pub(super) fn bucket(c: &CockpitInteriorContract) -> Vec<P38MeshPrim> {
    let base = Vec3::from_array(c.seat_reference_point_m);
    let lean = c.seat_back_recline_deg.to_radians().tan();
    let mut shell = MeshBuilder::new();
    let mut hardware = MeshBuilder::new();
    let mut webbing = MeshBuilder::new();
    let mut piping = MeshBuilder::new();

    pressing::pan(&mut shell, &mut hardware, &mut piping, base, lean);
    let mut thread = MeshBuilder::new();
    for side in [-1., 1.] {
        harness::anchor(&mut hardware, &mut webbing, &mut thread, base, side);
        let runner = base + Vec3::new(0.15 * side, 0.0, -0.028);
        hardware.cuboid(
            runner - Vec3::new(0.012, 0.0, 0.021),
            runner + Vec3::new(0.012, 0.290, 0.010),
        );
        for dy in [0.04, 0.24] {
            let at = base + Vec3::new(side * WIDTH, dy, 0.040);
            hardware.ellipsoid(at, Vec3::new(0.003, 0.005, 0.005), 12, 6);
            let high = runner + Vec3::Y * dy;
            hardware.casting(
                high + Vec3::Z * 0.029,
                Vec3::X * 0.012,
                Vec3::Y * 0.020,
                Vec3::Z * 0.024,
                0.006,
            );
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
    let plate = pressing::recess(base, &mut hardware);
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
            mat([0.099, 0.127, 0.074], 0.34, 0.41),
            piping,
        ),
        make(
            "BucketSeat/Hardware",
            mat([0.29, 0.28, 0.24], 0.74, 0.38),
            hardware,
        ),
        make(
            "BucketSeat/Stitching",
            mat([0.25, 0.202, 0.115], 0., 0.85),
            thread,
        ),
        make(
            "BucketSeat/Webbing",
            mat([0.125, 0.099, 0.053], 0.0, 0.88),
            webbing,
        ),
    ]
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
