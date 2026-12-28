//! Where the picture of a live screen lies in the drawn flight deck.

use glam::{DVec3, Vec3};
use sim_cockpit_3d::Glass;
use sim_maplibre::UsdAircraftAsset;

/// The glass of the live screen `name` of `asset` in the aircraft frame; `None` for a screen
/// it does not have.
pub(crate) fn glass_of(asset: &UsdAircraftAsset, name: &str) -> Option<Glass> {
    // Every vertex with its place on the picture, counted in faces right and down.
    let vertices: Vec<([f64; 2], DVec3)> = asset
        .live_screen_faces(name)
        .flat_map(|(part, tile)| {
            let [column, row] = tile.map(f64::from);
            part.vertices.iter().map(move |vertex| {
                let [u, v] = vertex.uv.map(f64::from);
                let at = Vec3::from(vertex.position).as_dvec3();
                let place = part.rest_to_aircraft.transform_point3(at);
                ([column + u, row + v], place)
            })
        })
        .collect();
    // The corner that lies furthest towards `right` and `down`, each one or minus one.
    let corner = |right: f64, down: f64| {
        let reach = |[x, y]: [f64; 2]| x * right + y * down;
        let furthest = vertices
            .iter()
            .max_by(|(a, _), (b, _)| reach(*a).total_cmp(&reach(*b)));
        furthest.map(|(_, place)| *place)
    };
    Some(Glass {
        top_left: corner(-1.0, -1.0)?,
        top_right: corner(1.0, -1.0)?,
        bottom_left: corner(-1.0, 1.0)?,
    })
}
