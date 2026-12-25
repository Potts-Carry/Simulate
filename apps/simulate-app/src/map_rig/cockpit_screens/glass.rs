//! Where the picture of a live screen lies in the drawn flight deck.

use glam::{DVec3, Vec3};
use sim_cockpit_3d::Glass;
use sim_maplibre::{PartSurface, UsdAircraftAsset};

/// The column and row of the face drawn on the part at `prim_path`, if it belongs to the
/// live screen `name`: such a part is called `<name>_<column>_<row>/print`.
fn tile_on(name: &str, prim_path: &str) -> Option<[f64; 2]> {
    let face = prim_path.strip_suffix("/print")?.rsplit('/').next()?;
    let tile = face.strip_prefix(name)?.strip_prefix('_')?;
    let (column, row) = tile.split_once('_')?;
    let place = |text: &str| text.parse::<u32>().ok().map(f64::from);
    Some([place(column)?, place(row)?])
}

/// The glass of the live screen `name` of `asset` in the aircraft frame; `None` for a screen
/// it does not have.
pub(crate) fn glass_of(asset: &UsdAircraftAsset, name: &str) -> Option<Glass> {
    let faces = asset.parts().iter().filter_map(|part| {
        let tile = tile_on(name, &part.prim_path)?;
        matches!(part.surface, PartSurface::Screen { .. }).then_some((part, tile))
    });
    // Every vertex with its place on the picture, counted in faces right and down.
    let vertices: Vec<([f64; 2], DVec3)> = faces
        .flat_map(|(part, [column, row])| {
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
