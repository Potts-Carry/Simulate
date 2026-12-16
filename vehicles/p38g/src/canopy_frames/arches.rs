//! Interior stiffeners on the sliding-light rails and rear bubble.
//! The arc stations are photographic estimates. See the scans and
//! observations in `design/cockpit_survey.json`. The cross-sections
//! and clear acrylic finish aft are inferred from the highlights.

use std::f32::consts::FRAC_PI_2;

use crate::canopy::{FULL_BOW_STEPS, HATCH_RAIL_A, HATCH_STEPS};
use crate::drawing::fs_to_y;
use crate::gondola::{GONDOLA_SECTIONS, canopy_point, section_y};
use crate::mesh::{Inside, MeshBuilder, P38MeshPrim, P38PartRole, fixed};
use crate::stations::CANOPY_GLASS;
use glam::Vec3;

const CROSSBAR: f32 = 139.16;
const BACKLIGHT: [f32; 2] = [166.25, 178.24];

fn on_pane(y: f32, angle: f32) -> Vec3 {
    for sections in GONDOLA_SECTIONS.windows(2) {
        if let [f, b] = sections {
            let (front, back) = (section_y(f), section_y(b));
            if (back..=front).contains(&y) {
                return canopy_point(front, angle)
                    .lerp(canopy_point(back, angle), (front - y) / (front - back));
            }
        }
    }
    canopy_point(y, angle)
}

// For an inclined panel the edges of an 18 mm band can differ in
// height by several millimetres. Seat each lip on its own section.
fn moulding(mesh: &mut MeshBuilder, station: f32, hinge: Option<Vec3>, profile: &[[f32; 2]]) {
    let (arc, steps, origin) = match hinge {
        Some(h) => (HATCH_RAIL_A, HATCH_STEPS, h),
        None => (FRAC_PI_2, FULL_BOW_STEPS, Vec3::ZERO),
    };
    let mut rows = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let a = arc * (2. * i as f32 / steps as f32 - 1.);
        let y = fs_to_y(station);
        let tangent = (on_pane(y, a + 0.001) - on_pane(y, a - 0.001)).normalize_or(Vec3::X);
        let inside = Vec3::Y.cross(tangent);
        let row = profile
            .iter()
            .map(|&[dy, h]| on_pane(y + dy, a) - origin + inside * h)
            .collect();
        rows.push(row);
    }
    mesh.loft(&rows, true, Inside::Axis);
}

pub(super) fn bridge(mesh: &mut MeshBuilder, hinge: Vec3) {
    moulding(
        mesh,
        CROSSBAR,
        Some(hinge),
        &[
            [-0.010, -0.0016],
            [-0.009, -0.0024],
            [0.009, -0.0024],
            [0.010, -0.0016],
            [0.010, 0.003],
            [0.004, 0.003],
            [0.004, 0.011],
            [0.0076, 0.011],
            [0.0076, 0.013],
            [0.0066, 0.014],
            [-0.0066, 0.014],
            [-0.0076, 0.013],
            [-0.0076, 0.011],
            [-0.004, 0.011],
            [-0.004, 0.003],
            [-0.010, 0.003],
        ],
    );
    let y = fs_to_y(CROSSBAR);
    for i in -6..=6 {
        let a = HATCH_RAIL_A * i as f32 / 6.5;
        let q = on_pane(y, a) - hinge;
        let t = on_pane(y, a + 0.001) - on_pane(y, a - 0.001);
        let n = t.cross(Vec3::Y).normalize_or(Vec3::Z);
        mesh.screw(q + n * 0.0023, n, 0.0037, 1.73 * i as f32);
        mesh.tube(q - n * 0.013, q - n * 0.0158, 0.0036, 0.0032, 6);
    }
}

pub(super) fn rear() -> P38MeshPrim {
    let mut acrylic = MeshBuilder::new();
    for station in BACKLIGHT {
        moulding(
            &mut acrylic,
            station,
            None,
            &[
                [-0.0093, -0.00005],
                [0.0093, -0.00005],
                [0.0093, 0.0024],
                [0.0082, 0.0038],
                [0.0047, 0.0046],
                [0.004, 0.0145],
                [0.0033, 0.0164],
                [0.0023, 0.0174],
                [-0.0023, 0.0174],
                [-0.0033, 0.0164],
                [-0.004, 0.0145],
                [-0.0047, 0.0046],
                [-0.0082, 0.0038],
                [-0.0093, 0.0024],
            ],
        );
    }
    let mut glass = CANOPY_GLASS;
    glass.diffuse_rgb = [0.765, 0.782, 0.718];
    glass.roughness = 0.16;
    glass.opacity = 0.51;
    fixed(
        "/P38g/Canopy/RearGlazingRibs",
        P38PartRole::CabinGlass,
        glass,
        acrylic,
    )
}
