use glam::DVec3;
use sim_core::AirframeArticulation;

use super::{SlotCameraRole, UsdAircraftAsset, UsdMeshPart, needles, p38};

fn bounds(part: &UsdMeshPart) -> [DVec3; 2] {
    let vertices = part
        .vertices
        .iter()
        .map(|v| DVec3::from(v.position.map(f64::from)));
    [
        vertices.clone().fold(DVec3::INFINITY, DVec3::min),
        vertices.fold(DVec3::NEG_INFINITY, DVec3::max),
    ]
}

fn surface(ball: &UsdMeshPart) -> (DVec3, f64) {
    let [a, b] = bounds(ball);
    let c = (a + b) * 0.5;
    let radius = c.y;
    assert!((0.004..0.0065).contains(&radius));
    let at = |i: u32| DVec3::from(ball.vertices[i as usize].position.map(f64::from)) - c;
    for &t in ball.indices.as_chunks::<3>().0 {
        let [p, q, r] = t.map(at);
        assert!((q - p).cross(r - p).dot(p) > 0.);
        assert!(
            t.into_iter()
                .all(|i| (at(i).length() - radius).abs() < 1e-7)
        );
    }
    (c, radius)
}

fn sweep(asset: &UsdAircraftAsset, slot: usize, name: &str) {
    let path = format!("/P38g/CockpitInterior/Instruments/{name}/{name}");
    let face = asset.parts().iter().find(|p| p.prim_path == path).unwrap();
    let (index, ball) = needles(asset)
        .into_iter()
        .find(|(_, p)| p.prim_path == format!("{path}/Pointer0"))
        .unwrap();
    let (centre, radius) = surface(ball);
    let [a, b] = bounds(face);
    let back = face
        .vertices
        .iter()
        .map(|v| DVec3::from(v.position.map(f64::from)))
        .filter(|v| (v.y - b.y).abs() < 1e-7);
    let lo = back.clone().fold(DVec3::INFINITY, DVec3::min);
    let hi = back.fold(DVec3::NEG_INFINITY, DVec3::max);
    let mut x = f64::INFINITY;
    for angle in -18..=18 {
        let mut art = AirframeArticulation::default();
        art.instrument_needles
            .set(slot, 0, (180. + f64::from(angle)).to_radians());
        let draws = asset.evaluate_draws(&art, SlotCameraRole::PilotEye);
        let draw = draws.iter().find(|d| d.part_index == index).unwrap();
        let p = (face.rest_to_aircraft.inverse() * draw.part_to_aircraft).transform_point3(centre);
        assert!(p.x < x);
        x = p.x;
        assert!(p.y + radius < b.y && p.y - radius < a.y);
        assert!(p.z - radius > lo.z && p.z + radius < hi.z);
    }
}

#[test]
fn both_balls_sweep_between_their_stops_clear_of_the_return_walls() {
    let asset = p38();
    sweep(&asset, 17, "directional_gyro");
    sweep(&asset, 18, "turn_and_bank");
}
