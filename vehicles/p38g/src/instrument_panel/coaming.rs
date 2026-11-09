//! The padded glare coaming: a hood over the board's arched crown, from just
//! proud of the board forward to the windscreen base. The period photographs
//! show it following the arch; its depth and thickness are not documented.

use glam::{DVec3, Vec3};

use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::MeshBuilder;

use super::panel_frame;

/// Gap between the crown and the hood's underside.
const CLEARANCE_M: f64 = 0.005;
/// Padding thickness.
const THICKNESS_M: f64 = 0.035;
/// How far the hood reaches toward the pilot past the board's front face.
const LIP_M: f64 = 0.03;
/// Aircraft `y` of the windscreen base, where the hood ends.
const WINDSCREEN_BASE_Y_M: f64 = 1.62;
/// Lowest corner of the outline the hood still follows: the shoulders.
const SHOULDER_UP_M: f32 = -0.04;

/// Adds the hood over the crown of the board to `mesh`, in aircraft axes.
pub(crate) fn coaming_hood(mesh: &mut MeshBuilder) {
    let contract = p38g_cockpit_contract();
    let frame = panel_frame();
    let crown: Vec<[f32; 2]> = contract
        .main_instrument_panel_outline_m
        .iter()
        .copied()
        .filter(|&[_, up]| up >= SHOULDER_UP_M)
        .collect();
    // Point on the crown `lift` above the outline, `toward_pilot` aft of the
    // board's front plane, in aircraft axes.
    let at = |[x, z]: [f32; 2], lift: f64, toward_pilot: f64| -> Vec3 {
        frame
            .transform_point3(DVec3::new(f64::from(x), -toward_pilot, f64::from(z) + lift))
            .as_vec3()
    };
    let forward = |p: Vec3| Vec3::new(p.x, WINDSCREEN_BASE_Y_M as f32, p.z);
    let low = |p| at(p, CLEARANCE_M, LIP_M);
    let high = |p| at(p, CLEARANCE_M + THICKNESS_M, LIP_M);
    for pair in crown.windows(2) {
        let &[a, b] = pair else {
            continue;
        };
        mesh.polygon(
            &[low(a), low(b), forward(low(b)), forward(low(a))],
            Vec3::NEG_Z,
        );
        mesh.polygon(
            &[high(a), high(b), forward(high(b)), forward(high(a))],
            Vec3::Z,
        );
        mesh.polygon(&[low(a), low(b), high(b), high(a)], Vec3::NEG_Y);
    }
    for (end, out) in [(crown.first(), Vec3::NEG_X), (crown.last(), Vec3::X)] {
        if let Some(&p) = end {
            mesh.polygon(&[low(p), high(p), forward(high(p)), forward(low(p))], out);
        }
    }
}
