use glam::Vec3;

use super::cabin_prims;
use crate::cockpit_reservation::p38g_cockpit_contract;
use crate::mesh::P38PartRole;

/// The pilot's face is at the design eyepoint: the head neither leans ahead of the
/// eye the cockpit is laid out for nor sits back from it.
#[test]
fn the_pilot_figure_has_its_eyes_on_the_design_eyepoint() {
    let eye = Vec3::from_array(p38g_cockpit_contract().design_eyepoint_m);
    let prims = cabin_prims();
    let helmet = prims
        .iter()
        .find(|p| p.prim_path.ends_with("PilotHelmet"))
        .expect("helmet");
    let front = helmet
        .vertices
        .iter()
        .map(|v| v.position[1])
        .fold(f32::MIN, f32::max);
    assert!((front - eye.y).abs() < 0.03, "helmet front at y {front}");
    assert!(
        prims
            .iter()
            .filter(|p| p.prim_path.contains("Pilot") || p.prim_path.ends_with("MaeWestVest"))
            .all(|p| p.role == P38PartRole::PilotFigure)
    );
}

/// The armour plate is 3/8 in thick, and nothing of the cabin pokes out through the
/// gondola's sides.
#[test]
fn armour_is_three_eighths_inch_and_the_cabin_stays_below_the_sills() {
    let prims = cabin_prims();
    let armour = prims
        .iter()
        .find(|p| p.prim_path.ends_with("SeatArmor"))
        .expect("armour");
    let ys: Vec<f32> = armour
        .vertices
        .iter()
        .filter(|v| v.position[2] > 0.72)
        .map(|v| v.position[1])
        .collect();
    let depth =
        ys.iter().copied().fold(f32::MIN, f32::max) - ys.iter().copied().fold(f32::MAX, f32::min);
    assert!((depth - 0.0095).abs() < 1e-4, "armour {depth} m thick");
    for prim in prims
        .iter()
        .filter(|p| p.role == P38PartRole::CabinInterior)
    {
        for v in &prim.vertices {
            let [x, _, z] = v.position;
            assert!(
                x.abs() > 0.40 || z < 0.80,
                "{} reaches z {z}",
                prim.prim_path
            );
        }
    }
}

/// No outside part (wing centre section, gear, gondola structure) reaches into the
/// cockpit between its walls, floor and sills.
#[test]
fn nothing_from_outside_shows_inside_the_cockpit() {
    let inside = |[x, y, z]: [f32; 3]| {
        x.abs() < super::wall_x(y) - 0.02
            && (-0.88..1.32).contains(&y)
            && (-0.21..super::sill_z(y) - 0.01).contains(&z)
    };
    for prim in crate::p38g_mesh_prims() {
        if prim.prim_path.starts_with("/P38g/CockpitInterior/") {
            continue;
        }
        let rest = prim.rest_to_aircraft.as_mat4();
        let intruder = prim
            .vertices
            .iter()
            .map(|v| {
                rest.transform_point3(Vec3::from_array(v.position))
                    .to_array()
            })
            .find(|p| inside(*p));
        assert!(
            intruder.is_none(),
            "{} reaches {intruder:?}",
            prim.prim_path
        );
    }
}

/// The side walls face the cockpit, so the pilot sees them rather than
/// through them.
#[test]
fn the_side_walls_face_the_cockpit() {
    let prims = cabin_prims();
    let tub = prims
        .iter()
        .find(|p| p.prim_path.ends_with("TubAndBulkheads"))
        .expect("tub");
    let walls: Vec<_> = tub
        .vertices
        .iter()
        .filter(|v| {
            let [x, y, z] = v.position;
            (x.abs() - super::wall_x(y)).abs() < 1e-3 && (-0.85..1.3).contains(&y) && z > 0.3
        })
        .collect();
    assert!(!walls.is_empty());
    for v in walls {
        assert!(
            v.position[0] * v.normal[0] < 0.0,
            "wall at {:?} faces {:?}",
            v.position,
            v.normal
        );
    }
}
