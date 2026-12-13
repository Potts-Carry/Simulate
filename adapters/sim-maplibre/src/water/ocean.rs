//! Rasterize only the ocean class at DEM pixel centres. Process polygon
//! rings together so mapped islands and nested lagoons keep their relief.

use sim_scenery::TileId;

use super::mvt::{WaterPolygon, decode_mvt_water_polygons};

/// Sample an ocean vector tile (or its sub-tile for overzoomed elevation).
pub(crate) fn ocean_mask(
    bytes: &[u8],
    tile: TileId,
    vector_zoom: u8,
    side: usize,
) -> Option<Vec<bool>> {
    let ratio = 1_u32.checked_shl(u32::from(tile.zoom.checked_sub(vector_zoom)?))?;
    let scale = f64::from(ratio) * side as f64;
    let offset = [tile.x % ratio, tile.y % ratio].map(|n| f64::from(n) * side as f64);
    let mut mask = vec![false; side.checked_mul(side)?];
    for poly in decode_mvt_water_polygons(bytes).iter().filter(|p| p.ocean) {
        fill_polygon(&mut mask, side, poly, scale, offset);
    }
    mask.iter().any(|&water| water).then_some(mask)
}

fn fill_polygon(
    mask: &mut [bool],
    side: usize,
    poly: &WaterPolygon,
    scale: f64,
    [dx, dy]: [f64; 2],
) {
    let project = |[x, y]: [f64; 2]| [x * scale / poly.extent - dx, y * scale / poly.extent - dy];
    let mut crossings = vec![Vec::new(); side];
    for ring in std::iter::once(&poly.exterior).chain(&poly.holes) {
        let Some(&last) = ring.last() else {
            continue;
        };
        let mut a = project(last);
        for b in ring.iter().copied().map(project) {
            let [ax, ay] = a;
            let [bx, by] = b;
            a = b;
            let start = (ay.min(by) - 0.5).ceil() as usize;
            let end = (ay.max(by) - 0.5).ceil() as usize;
            for (y, cuts) in crossings.iter_mut().enumerate().take(end).skip(start) {
                let x = ax + (bx - ax) * (y as f64 + 0.5 - ay) / (by - ay);
                cuts.push((x - 0.5).ceil() as usize);
            }
        }
    }
    for (row, mut xs) in mask.chunks_exact_mut(side).zip(crossings) {
        xs.sort_unstable();
        for &[start, end] in xs.as_chunks::<2>().0 {
            if let Some(run) = row.get_mut(start..end.min(side)) {
                run.fill(true);
            }
        }
    }
}
