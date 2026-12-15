//! Fixed markings traced by eye on the surviving board of 43-2285.
//! Graduation spacing is approximate. Unreadable legends and moving pointers
//! are omitted so the relief cannot show a false instrument reading.

use glam::{DMat4, Vec3};

use super::{BEZEL_PROUD_M, EMPTY_INSTRUMENT, FACE_RECESS_M, Opening};
use crate::mesh::{MeshBuilder, P38MeshPrim, P38PartRole, mat, part};

pub(super) fn details(frame: DMat4, openings: &[Opening]) -> [P38MeshPrim; 3] {
    let mut ivory = MeshBuilder::new();
    let mut screws = MeshBuilder::new();
    let mut slots = MeshBuilder::new();
    for o in openings {
        super::fittings::add_relief(&mut screws, &mut slots, o);
        let r = o.dial_radius();
        let ring = o.hole_radius() + 0.0008;
        for i in 0..4 {
            let a = (i as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
            let radial = Vec3::new(a.sin(), 0.0, a.cos());
            let head = o.at(BEZEL_PROUD_M) + radial * ring;
            screws.ellipsoid(head, Vec3::new(0.0024, 0.0009, 0.0024), 10, 6);
            slots.slab(
                head - Vec3::Y * 0.00087,
                radial * 0.0018,
                Vec3::Y * 0.00006,
                radial.cross(Vec3::Y) * 0.00034,
            );
        }
        if o.instrument != EMPTY_INSTRUMENT {
            continue;
        }
        let centre = o.at(BEZEL_PROUD_M - FACE_RECESS_M + 0.001);
        match o.slot.as_str() {
            "flap_and_gear_position" => outline(&mut ivory, centre, r),
            "dual_indicator_right" | "dual_indicator_lower" => {
                for sign in [-1.0, 1.0] {
                    scale(&mut ivory, centre, r, sign * 1.57, 0.83);
                    let from = centre + Vec3::new(-0.52, 0.0, sign * 0.50) * r;
                    let to = centre + Vec3::new(0.52, 0.0, -sign * 0.50) * r;
                    ivory.tube(from, to, 0.00038, 0.00038, 6);
                }
            }
            "ammeter" => scale(&mut ivory, centre, r, 0.0, 0.98),
            "carburetor_air_temperature" => scale(&mut ivory, centre, r, 0.0, 2.22),
            _ => {}
        }
    }
    let detail = |name: &str, material, mesh| {
        part(
            &format!("/P38g/CockpitInterior/InstrumentPanel/{name}"),
            P38PartRole::CabinInterior,
            material,
            frame,
            mesh,
        )
    };
    [
        detail("CaseMarkings", mat([0.66, 0.60, 0.45], 0.0, 0.73), ivory),
        detail("Screws", mat([0.25, 0.245, 0.22], 0.79, 0.42), screws),
        detail("Slots", mat([0.009, 0.009, 0.01], 0.0, 0.89), slots),
    ]
}

fn scale(mesh: &mut MeshBuilder, centre: Vec3, r: f32, axis: f32, half_arc: f32) {
    let count = if half_arc > 1.0 { 40 } else { 20 };
    for i in 0..=count {
        let a = axis + half_arc * (2.0 * i as f32 / count as f32 - 1.0);
        let ray = Vec3::new(a.sin(), 0.0, a.cos());
        let h = if i % 5 == 0 { 0.095 } else { 0.046 };
        mesh.slab(
            centre + ray * r * (0.91 - h),
            ray * r * h,
            Vec3::Y * 0.00012,
            ray.cross(Vec3::Y) * 0.00045,
        );
    }
}

fn outline(mesh: &mut MeshBuilder, centre: Vec3, r: f32) {
    for sign in [-1.0, 1.0] {
        let profile = [
            (0.0, 0.69),
            (0.07, 0.57),
            (0.09, 0.17),
            (0.76, 0.07),
            (0.79, -0.04),
            (0.08, -0.04),
            (0.04, -0.52),
            (0.24, -0.62),
            (0.24, -0.69),
            (0.0, -0.66),
        ];
        let points = profile.map(|(x, z)| centre + Vec3::new(x * sign, 0.0, z) * r);
        crate::cockpit_controls::polyline(mesh, &points, 0.00073, 8);
    }
}
