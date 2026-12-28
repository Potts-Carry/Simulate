//! The wing's nose round the cabin air scoops is one smooth sheet to the eye.

use std::collections::HashMap;

use glam::Vec3;

use super::{TestError, UsdAircraftAsset};

#[test]
fn the_nose_of_the_wing_is_lit_without_a_step_beside_the_scoops() -> Result<(), TestError> {
    let asset = UsdAircraftAsset::embedded_n642sp()?;
    let wing = asset
        .parts()
        .iter()
        .find(|part| part.prim_path == "/C172/Airframe/HighWingTrim")
        .ok_or("no wing")?;
    let mut lit: HashMap<[i32; 3], Vec<Vec3>> = HashMap::new();
    for vertex in &wing.vertices {
        let [x, y, z] = vertex.position;
        // Ahead of the spar, from the root cap out over the patch that carries the mouth.
        if (0.62..1.05).contains(&x.abs()) && y > 0.31 && z > 0.6 {
            let place = [x, y, z].map(|m| (m * 1e5).round() as i32);
            let normal = Vec3::from(vertex.normal).normalize();
            lit.entry(place).or_default().push(normal);
        }
    }
    assert!(lit.len() > 100, "only {} places found", lit.len());
    let steps = lit.iter().flat_map(|(place, normals)| {
        let step = |normal: &Vec3| normal.angle_between(normals[0]).to_degrees();
        normals.iter().map(move |normal| (step(normal), place))
    });
    let worst = steps.max_by(|a, b| a.0.total_cmp(&b.0));
    assert!(
        worst.is_some_and(|(step, _)| step < 1.),
        "worst step (deg, 0.01 mm): {worst:?}"
    );
    Ok(())
}
