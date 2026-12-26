//! What makes the pedestal's panels dense (`cockpit_01`): the white lines that tie the fuel
//! switches to their gauges, the selector heads, the ruled push-cap columns, the plate under
//! the trim wheel, and the rounded ends of the casting. Lettering stays unreadable marks.

use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use crate::drawing::{INCH_M, station_to_m};
use crate::faceplate::{Face, PanelKit};
use crate::mesh::MeshBuilder;

/// Radius of the casting's outboard edges, inches.
pub(super) const EDGE_RADIUS_IN: f32 = 0.55;

/// Closes a casting of side `profile` `(FS, WL)` with a rounded end that starts at buttline `bl`
/// and swells toward `side`.
pub(super) fn round_end(mesh: &mut MeshBuilder, profile: &[(f32, f32)], bl: f32, side: f32) {
    const STEPS: u8 = 5;
    let n = profile.len().max(1) as f32;
    let (fs, wl) = profile
        .iter()
        .fold((0.0, 0.0), |(a, b), p| (a + p.0 / n, b + p.1 / n));
    let row = |step: u8| -> (Vec<Vec3>, Vec3) {
        let (sin, cos) = (FRAC_PI_2 * f32::from(step) / f32::from(STEPS)).sin_cos();
        let at = bl + side * EDGE_RADIUS_IN * sin;
        let middle = station_to_m(fs, at, wl);
        let inset = EDGE_RADIUS_IN * INCH_M * (1.0 - cos);
        let ring = profile
            .iter()
            .map(|&(f, w)| {
                let p = station_to_m(f, at, w);
                p + (middle - p).normalize_or_zero() * inset
            })
            .collect();
        (ring, middle)
    };
    for step in 0..STEPS {
        let ((near, middle), (far, _)) = (row(step), row(step.wrapping_add(1)));
        let next_near = near.iter().cycle().skip(1);
        let next_far = far.iter().cycle().skip(1);
        for (((&a, &b), &c), &d) in near.iter().zip(&far).zip(next_far).zip(next_near) {
            mesh.polygon(&[a, b, c, d], (a + b + c + d) * 0.25 - middle);
        }
    }
    mesh.polygon(&row(STEPS).0, Vec3::X * side);
}

/// Lines between the fuel switches and gauges on fuel deck `f`, and the pale edge below them.
pub(super) fn add_fuel_lines(kit: &mut PanelKit, f: Face) {
    for x in [-0.9_f32, 0.7, 5.7, 7.3] {
        for dx in [-0.42_f32, 0.42] {
            kit.rule(f, [x + dx, 3.1], [x + dx, 6.8]);
        }
    }
    for (a, b) in [(-1.32_f32, 1.12_f32), (5.28, 7.72)] {
        for y in [3.1_f32, 4.2, 5.3] {
            kit.rule(f, [a, y], [b, y]);
        }
        kit.legend(f, [0.5 * (a + b), 4.75], 1.2);
        kit.legend(f, [0.5 * (a + b), 3.65], 1.4);
    }
    for x in [-1.7_f32, 0.8, 3.2, 5.6, 8.0] {
        kit.rule(f, [x - 0.3, -0.55], [x - 0.3, -2.0]);
        kit.rule(f, [x + 0.3, -0.55], [x + 0.3, -2.0]);
        kit.legend(f, [x, -2.15], 0.9);
    }
    for y in [-2.0_f32, -2.34, -2.38] {
        kit.rule(f, [-2.0, y], [8.3, y]);
    }
}

/// Four selector heads across fuel deck `f`: rotary ones outside, push selectors between them.
pub(super) fn add_selector_heads(kit: &mut PanelKit, f: Face) {
    for (i, x) in [-1.33_f32, 1.77, 4.87, 7.95].into_iter().enumerate() {
        kit.plate(f, [x, -3.75], [3.02, 2.4]);
        kit.legend(f, [x, -2.85], 2.2);
        if i == 0 || i == 3 {
            kit.knob(f, [x - 0.75, -3.9], 0.30);
            kit.knob(f, [x + 0.75, -3.9], 0.30);
            kit.legend(f, [x, -4.65], 1.8);
        } else {
            for dx in [-0.95_f32, 0.0, 0.95] {
                kit.legend(f, [x + dx, -3.35], 0.6);
                kit.toggle(f, [x + dx, -4.15]);
            }
        }
    }
}

/// Ruled columns with pale push caps on the port plate of shelf `f`, the row of small knobs
/// ahead of the trim wheel, and the detent marks beside the flap handle.
pub(super) fn add_shelf_details(kit: &mut PanelKit, pale: &mut MeshBuilder, f: Face) {
    for x in [-6.45_f32, -4.75, -3.05] {
        kit.rule(f, [x, 3.1], [x, -1.4]);
    }
    for x in [-7.3_f32, -5.6, -3.9] {
        pale.casting(
            f.on_plate([x, -0.2]) + f.normal() * 0.0016,
            f.right_axis() * 0.0112,
            f.up_axis() * 0.0080,
            f.normal() * 0.0016,
            0.0014,
        );
    }
    for (i, x) in [-1.9_f32, -0.9, 0.1, 1.1, 2.1].into_iter().enumerate() {
        if i % 2 == 0 {
            kit.knob(f, [x, 2.45], 0.22);
        } else {
            kit.toggle(f, [x, 2.45]);
        }
    }
    for y in [3.0_f32, 2.0, 1.0, 0.0, -1.0, -1.9] {
        kit.rule(f, [4.25, y], [4.65, y]);
        kit.rule(f, [5.75, y], [6.15, y]);
    }
}

/// Square pale plate the trim wheel turns on, screwed to shelf `f`.
pub(super) fn add_trim_plate(grey: &mut MeshBuilder, f: Face) {
    grey.casting(
        f.at([0.1, -0.95]) + f.normal() * 0.0022,
        f.right_axis() * (2.35 * INCH_M),
        f.up_axis() * (2.3 * INCH_M),
        f.normal() * 0.0014,
        0.004,
    );
}
