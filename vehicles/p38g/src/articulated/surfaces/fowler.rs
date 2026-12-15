//! Sliding supports across the open Fowler slot. Rail spacing, section
//! and bearing sizes are visual estimates. Each pair carries the panel's
//! hinge line while the panel itself also pitches about that line.
use super::Surface;
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, part};
use crate::stations::GEAR_ALUMINIUM;
use glam::{DMat4, DVec3};

/// Aft and down displacement at full extension in aircraft axes, metres.
pub const FOWLER_TRAVEL_M: DVec3 = DVec3::new(0.0, -0.22, -0.045);

pub(super) fn supports(surface: &Surface, half: f32) -> P38MeshPrim {
    let mut rails = MeshBuilder::new();
    let axis = surface.axis;
    let along = -FOWLER_TRAVEL_M.as_vec3().normalize();
    let up = axis.cross(along).normalize();
    let web = up.cross(along).normalize();
    for s in [-1.0, 1.0] {
        let pin = axis * (s * (half - 0.105) / axis.x);
        let centre = pin + along * 0.145;
        rails.slab(centre, web * 0.003, along * 0.145, up * 0.012);
        for edge in [-1.0, 1.0] {
            let flange = centre + up * (0.012 * edge);
            rails.slab(flange, web * 0.012, along * 0.145, up * 0.002);
            let outward = axis * edge;
            rails.tube(
                pin + outward * 0.012,
                pin + outward * 0.019,
                0.013,
                0.013,
                20,
            );
            rails.tube(
                pin + outward * 0.019,
                pin + outward * 0.023,
                0.008,
                0.008,
                6,
            );
        }
        rails.tube(pin - axis * 0.012, pin + axis * 0.012, 0.018, 0.018, 24);
    }
    let mut p = part(
        &surface.path.replace("/Wing/Flap", "/Wing/FowlerRail"),
        P38PartRole::CabinExterior,
        GEAR_ALUMINIUM,
        DMat4::from_translation(surface.pivot.as_dvec3()),
        rails,
    );
    p.custom_hinge_axis = Some(axis.as_dvec3());
    p
}
