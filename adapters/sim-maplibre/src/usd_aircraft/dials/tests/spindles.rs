use glam::DVec3;

use super::{UsdAircraftAsset, UsdMeshPart, p38};

fn part<'a>(asset: &'a UsdAircraftAsset, suffix: &str) -> &'a UsdMeshPart {
    asset
        .parts()
        .iter()
        .find(|p| p.prim_path.ends_with(suffix))
        .unwrap()
}

fn relative_to<'a>(
    part: &'a UsdMeshPart,
    hub: &UsdMeshPart,
) -> impl Iterator<Item = DVec3> + Clone + use<'a> {
    let matrix = hub.rest_to_aircraft.inverse() * part.rest_to_aircraft;
    part.vertices.iter().map(move |vertex| {
        matrix.transform_point3(DVec3::from(vertex.position.map(f64::from))) * 1000.
    })
}

// A rotation about local Y preserves each vertex's depth and radius.
// A lower bound on the unrotated Z also bounds every triangle away
// from the arbor, even where the diamond is nearly edge-on.
#[test]
fn diamond_hands_clear_the_caps_through_a_full_turn() {
    let asset = p38();
    let caps = part(&asset, "/Spindles/Caps");
    let discs = part(&asset, "/Spindles/Shields");
    for unit in [
        "engine_rpm_left/tachometer_0",
        "engine_rpm_right/tachometer_1",
    ] {
        let hub = part(&asset, &format!("/{unit}/Hub"));
        let needle = part(&asset, &format!("/{unit}/Pointer0"));
        assert!(needle.needle_channel.is_some());
        let radius = relative_to(hub, hub)
            .map(|p| p.x.hypot(p.z))
            .fold(0., f64::max);
        let hand = relative_to(needle, hub);
        assert!(
            hand.clone()
                .all(|p| p.z > radius + 0.28 && p.x.hypot(p.z) < 31.5 && p.y < 0.)
        );
        assert!(hand.clone().any(|p| p.z > 30.));
        assert!(
            hand.clone()
                .any(|p| p.x.abs() > 1.75 && (23.0..25.0).contains(&p.z))
        );
        let top = hand.map(|p| -p.y).fold(0., f64::max);
        for (fitting, limit) in [(caps, 5.5), (discs, 11.8)] {
            let mut extent: f64 = 0.;
            for p in relative_to(fitting, hub).filter(|p| p.x.hypot(p.z) < 34.) {
                assert!(-p.y > top + 0.2 && -p.y < 5.65, "{} {p}", fitting.prim_path);
                extent = extent.max(p.x.hypot(p.z));
            }
            assert!(extent >= limit && extent < limit + 5.);
        }
    }
}
