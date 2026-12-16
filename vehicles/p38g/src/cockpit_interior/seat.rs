//! Formed sheet pan and belt anchors in the foreground of Lockheed's
//! wing photographs. The profile is estimated against the wheel. The
//! contract fixes the pan/back intersection and back inclination.

use glam::Vec3;

mod cover;
mod harness;
mod pressing;
mod runners;
use crate::cockpit_reservation::CockpitInteriorContract;
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed, mat};
use crate::stations::COCKPIT_GREEN;

const WIDTH: f32 = 0.225;
const DEPTH: f32 = 0.311;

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
    }
    let make = |name: &str, m, mesh| {
        fixed(
            &format!("/P38g/CockpitInterior/{name}"),
            P38PartRole::CabinInterior,
            m,
            mesh,
        )
    };
    let plate = cover::recess(base, &mut hardware);
    let seat = make("BucketSeat", COCKPIT_GREEN, shell);
    vec![
        seat,
        make(
            "BucketSeat/Runners",
            mat([0.077, 0.094, 0.066], 0.44, 0.425),
            runners::pair(c, base),
        ),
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
            mat([0.42, 0.416, 0.389], 0.72, 0.287),
            hardware,
        ),
        make(
            "BucketSeat/Stitching",
            mat([0.19, 0.155, 0.081], 0., 0.85),
            thread,
        ),
        make(
            "BucketSeat/Webbing",
            mat([0.079, 0.066, 0.036], 0.0, 0.88),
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
