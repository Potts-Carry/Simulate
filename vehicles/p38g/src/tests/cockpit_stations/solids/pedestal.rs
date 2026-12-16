use super::{P38MeshPrim, check, prims};
use glam::Vec2;

#[test]
fn the_demand_regulator_has_a_closed_cover_castings_and_bent_duct() {
    let parts = prims();
    for key in [
        "oxygen_regulator/print",
        "OxygenSeal",
        "OxygenDot",
        "OxygenRings",
        "Diaphragm",
        "Regulator",
        "RegulatorHose",
        "Studs",
        "Bypass",
        "WheelCrests",
        "Diluter",
        "Couplings",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/Pedestal/{key}"));
    }
}

// Work in printed coordinates so an incorrect alignment between the two
// enamel marks, the cutouts and the lettering also moves the probes.
fn obstructed(part: &P38MeshPrim, x_mm: f32, y_mm: f32) -> bool {
    let point = Vec2::splat(0.5) + Vec2::new(x_mm, -y_mm) * (31. / 64. / 42.8);
    part.indices.as_chunks::<3>().0.iter().any(|face| {
        let [a, b, c] = face.map(|i| Vec2::from(part.vertices[i as usize].uv));
        let s = (b - a).perp_dot(c - a);
        if s.abs() < 1.0e-10 {
            return false;
        }
        [(a, b), (b, c), (c, a)]
            .into_iter()
            .all(|(u, v)| (v - u).perp_dot(point - u) * s.signum() >= -1.0e-9)
    })
}

#[test]
fn the_rotated_a12_drawing_clears_the_diaphragm_and_pin_holes() {
    let parts = prims();
    let face = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/oxygen_regulator/print"))
        .unwrap();
    assert!(!obstructed(face, 0., 0.));
    for i in 0..8 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let solid = |x, y| obstructed(face, x * c + y * s, y * c - x * s);
        for y in [7.5, 13., 17., 20., 38.] {
            assert!(!solid(0., y), "sector {i} blocked at {y}");
        }
        for y in [5., 22., 35., 40.] {
            assert!(solid(0., y), "sector {i} missing rim at {y}");
        }
        for x in [-3., 3.] {
            assert!(solid(x, 8.));
            assert!(!solid(x, 17.));
        }
    }
}

#[test]
fn the_flow_capsule_and_warning_lamp_are_closed() {
    let parts = prims();
    for key in [
        "FlowGlass",
        "flow_a1/print",
        "FlowFloat",
        "FlowTube",
        "FlowBands",
        "FlowBezel",
        "FlowMount",
        "FlowScreen",
        "PressureLamp",
        "Controls",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/Pedestal/{key}"));
    }
    let glass = parts
        .iter()
        .find(|p| p.prim_path.ends_with("/FlowGlass"))
        .unwrap();
    let axis = glam::Vec3::new(0., -0.8862, 0.4633);
    let centre = glam::Vec3::new(-0.0587, 0.59455, -0.06185);
    let mut planar = 0_usize;
    for v in &glass.vertices {
        let d = glam::Vec3::from(v.position) - centre;
        if d.cross(axis).length() < 0.0241 {
            let n = glam::Vec3::from(v.normal);
            assert!(n.dot(axis).abs() > 0.9999, "curved front {n:?}");
            planar = planar.wrapping_add(1);
        }
    }
    assert!(planar > 100);
}

#[test]
fn the_primer_has_a_pierced_deck_rolled_grip_and_closed_crown() {
    let parts = prims();
    for key in [
        "primer_index/print",
        "PrimerGrip",
        "primer_handle/print",
        "PrimerDeck",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/Pedestal/{key}"));
    }
}

#[test]
fn the_trim_window_register_dial_and_crank_are_closed() {
    let parts = prims();
    for key in [
        "Pedestal",
        "Pedestal/Hardware",
        "Pedestal/Controls",
        "Pedestal/Web",
        "Pedestal/Enamel",
        "Pedestal/TrimRim",
        "Pedestal/rudder_trim/print",
        "RudderTab",
        "RudderTab/Pointer",
        "RudderTab/Handle",
        "RudderTab/Dial",
        "RudderTab/Divisions",
    ] {
        check(&parts, &format!("/P38g/CockpitInterior/{key}"));
    }
}
