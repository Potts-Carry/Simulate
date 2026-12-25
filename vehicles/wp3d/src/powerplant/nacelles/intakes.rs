//! Mouths of the arched Allison `T56-A-14` compressor intakes and the crescent oil-cooler
//! inlets below the spinners: painted rolled lips and recessed ducts.

use std::f32::consts::{PI, TAU};

use glam::Vec3;

use crate::drawing::{bl_to_x, fs_to_y, wl_to_z};
use crate::mesh::{Inside, MeshBuilder};
use crate::stations::NacelleSpec;

/// Compressor intake mouth aft of the propeller plane, inches.
pub(crate) const INTAKE_MOUTH_AFT_IN: f32 = 19.0;
/// Compressor intake centre above the thrust line, metres.
pub(crate) const INTAKE_CENTRE_M: f32 = 0.593;
/// Oil-cooler mouth aft of the propeller plane, inches.
pub(crate) const CHIN_MOUTH_AFT_IN: f32 = 24.0;
/// Oil-cooler mouth centre below the thrust line, metres.
pub(crate) const CHIN_CENTRE_M: f32 = 0.6215;

/// Where an intake mouth sits and how large it is, metres in the aircraft frame.
struct Mouth {
    centre: Vec3,
    half_width: f32,
    half_height: f32,
    lip: f32,
}

/// Wide compressor intake standing directly on the spinner line, its lip a thick painted roll.
/// The opening is `0.40 m` high over its lip in both `ext_04` and `ext_06`.
pub(super) fn add_compressor_mouth(
    lips: &mut MeshBuilder,
    ducts: &mut MeshBuilder,
    spec: &NacelleSpec,
) {
    let mouth = Mouth {
        centre: mouth_centre(spec, INTAKE_MOUTH_AFT_IN, INTAKE_CENTRE_M),
        half_width: 0.350,
        half_height: 0.1775,
        lip: 0.045,
    };
    add_mouth(lips, ducts, &mouth, 0.60);
}

/// Crescent oil-cooler inlet tucked under the spinner.
pub(super) fn add_oil_cooler_mouth(
    lips: &mut MeshBuilder,
    ducts: &mut MeshBuilder,
    spec: &NacelleSpec,
) {
    let mouth = Mouth {
        centre: mouth_centre(spec, CHIN_MOUTH_AFT_IN, -CHIN_CENTRE_M),
        half_width: 0.300,
        half_height: 0.072,
        lip: 0.024,
    };
    add_mouth(lips, ducts, &mouth, 0.35);
}

fn mouth_centre(spec: &NacelleSpec, aft_in: f32, above_thrust_m: f32) -> Vec3 {
    Vec3::new(
        bl_to_x(spec.bl_in),
        fs_to_y(spec.prop_disk_fs_in + aft_in),
        wl_to_z(spec.thrust_wl_in) + above_thrust_m,
    )
}

/// Rolled lip and dark duct behind an elliptical mouth.
fn add_mouth(lips: &mut MeshBuilder, ducts: &mut MeshBuilder, mouth: &Mouth, depth: f32) {
    let ring = |aft: f32, grow: f32| {
        ellipse_ring(
            mouth.centre.x,
            mouth.centre.y - aft,
            mouth.centre.z,
            mouth.half_width + grow,
            mouth.half_height + grow,
            44,
        )
    };
    let roll = mouth.lip;
    let lip_rings: Vec<Vec<Vec3>> = (0..=10_usize)
        .map(|i| {
            // Half circle from the outer skin, round the front, to the duct wall.
            let a = PI * i as f32 / 10.0;
            ring(-0.9 * roll * a.sin(), 0.5 * roll * a.cos())
        })
        .collect();
    lips.loft(&lip_rings, false, Inside::ReverseWinding);
    let throat = [ring(0.0, -0.5 * roll), ring(depth, -0.7 * roll)];
    ducts.loft(&throat, false, Inside::ReverseWinding);
    if let Some(back) = throat.last() {
        ducts.polygon(back, Vec3::Y);
    }
}

fn ellipse_ring(cx: f32, y: f32, cz: f32, rx: f32, rz: f32, segs: u32) -> Vec<Vec3> {
    (0..segs)
        .map(|i| {
            let a = TAU * i as f32 / segs as f32;
            Vec3::new(cx + rx * a.cos(), y, cz + rz * a.sin())
        })
        .collect()
}
