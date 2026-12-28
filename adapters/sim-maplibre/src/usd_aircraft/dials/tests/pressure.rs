use glam::{DVec3, Vec2, Vec3};
use sim_core::{AirframeArticulation, InstrumentNeedles};

use super::{PartRole, SlotCameraRole, UsdAircraftAsset, UsdMeshPart, p38};
use crate::usd_aircraft::{dials::attach_pack, procedural::p38_part};

// The standard inch drum is driven by four wheel channels when the
// package supplies no pressure-ring artwork. Exercise the normal bake.
pub(super) fn separate_wheels() -> UsdAircraftAsset {
    let pack = sim_p38g::p38g_instrument_pack().unwrap();
    let mut parts: Vec<_> = sim_p38g::p38g_mesh_prims()
        .into_iter()
        .filter(|p| p.prim_path.ends_with("/flight_altimeter/altimeter"))
        .map(p38_part)
        .collect();
    assert_eq!(parts.len(), 1);
    attach_pack(
        &mut parts,
        &pack,
        Vec::new(),
        Default::default(),
        &[],
        &mut Default::default(),
    )
    .unwrap();
    UsdAircraftAsset::from_parts(parts)
}

fn covers(face: &UsdMeshPart, target: Vec2) -> bool {
    face.indices.as_chunks::<3>().0.iter().any(|ix| {
        let [a, b, c] = ix.map(|i| {
            let [x, _, z] = face.vertices[i as usize].position;
            Vec2::new(x, z)
        });
        let area = (b - a).perp_dot(c - a);
        area.abs() > 1e-11
            && [(a, b), (b, c), (c, a)]
                .iter()
                .all(|(p, q)| (*q - *p).perp_dot(target - *p) * area.signum() >= -1e-11)
    })
}

#[test]
fn the_pressure_ring_spans_the_opening_and_turns_under_the_index() {
    let asset = p38();
    let (i, ring) = asset
        .parts()
        .iter()
        .enumerate()
        .find(|(_, p)| p.prim_path.ends_with("/altimeter/PressureScale"))
        .unwrap();
    let face = asset
        .parts()
        .iter()
        .find(|p| p.prim_path.ends_with("/flight_altimeter/altimeter"))
        .unwrap();
    assert_eq!(ring.role, PartRole::InstrumentCard);
    let channel = InstrumentNeedles::card_channel(1, 0).unwrap();
    assert_eq!(ring.needle_channel, Some(channel));
    let local = face.rest_to_aircraft.inverse() * ring.rest_to_aircraft;
    let centre = local.transform_point3(DVec3::ZERO);
    let shift = Vec2::new(centre.x as f32, centre.z as f32);
    for deg in [-14_f32, -12., -4., 0., 8., 12., 14.] {
        let (sin, cos) = deg.to_radians().sin_cos();
        for r in [0.58, 0.61, 0.70, 0.82, 0.85] {
            let p = Vec2::new(cos, -sin) * r * 0.034;
            let open = deg.abs() < 13. && r > 0.6 && r < 0.83;
            assert_eq!(covers(face, p + shift), !open, "{deg} at {r}");
            assert!(covers(ring, p));
        }
    }
    let y = |p: &UsdMeshPart, position: [f32; 3]| {
        (face.rest_to_aircraft.inverse() * p.rest_to_aircraft)
            .transform_point3(Vec3::from(position).as_dvec3())
            .y
    };
    let plate = face
        .vertices
        .iter()
        .map(|v| y(face, v.position))
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        ring.vertices
            .iter()
            .all(|v| y(ring, v.position) > plate + 0.00018)
    );
    let mut state = AirframeArticulation::default();
    state
        .instrument_needles
        .set_card(1, 0, (-10_f64).to_radians(), 0., true);
    let draws = asset.evaluate_draws(&state, SlotCameraRole::PilotEye);
    let draw = draws.iter().find(|d| d.part_index == i).unwrap();
    let (s, c) = 10_f64.to_radians().sin_cos();
    let under = draw
        .part_to_aircraft
        .transform_vector3(DVec3::new(c, 0., -s));
    assert!(under.dot(face.rest_to_aircraft.transform_vector3(DVec3::X)) > 0.99999);
    state.instrument_needles.set_card(1, 0, 0., 0., false);
    assert!(
        !asset
            .evaluate_draws(&state, SlotCameraRole::PilotEye)
            .iter()
            .any(|d| d.part_index == i)
    );
}
