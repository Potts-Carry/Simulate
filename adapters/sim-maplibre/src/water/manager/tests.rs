//! In-memory shore for exercising the full render graph without TileJSON or network I/O.

use super::*;
use crate::water::{
    mvt::{DecodedMvtWater, MvtBridgeSegment, WaterPolygon},
    triangulate::{build_water_tile_mesh, earth_radius_m},
};

impl OsmWaterManager {
    pub(crate) const TEST_TILE: sim_scenery::TileId = sim_scenery::TileId {
        zoom: WATER_TILE_ZOOM,
        x: 2411,
        y: 3080,
    };

    /// Place the viewer over water a few metres south of an east-west shoreline.
    pub(crate) fn install_test_shore(&mut self, bridge: bool) -> Result<Geodetic, &'static str> {
        let sim_scenery::TileId { x, y, .. } = Self::TEST_TILE;
        let mut vector = DecodedMvtWater::default();
        vector.polygons.push(WaterPolygon {
            ocean: true,
            extent: 4096.0,
            exterior: vec![[-64., 2028.], [4160., 2028.], [4160., 4160.], [-64., 4160.]],
            holes: Vec::new(),
        });
        if bridge {
            vector.bridges.push(MvtBridgeSegment {
                points: vec![[2010., 2010.], [2010., 2180.]],
                extent: 4096.0,
                half_width_m: 4.0,
                is_polygon: false,
            });
        }
        let tile = build_water_tile_mesh(WATER_TILE_ZOOM, x, y, &vector, earth_radius_m())
            .ok_or("missing shore mesh")?;
        assert!(!tile.shoreline.is_empty() && !tile.spray.is_empty());
        assert_eq!(!tile.bridge_indices.is_empty(), bridge);
        let anchor = tile.anchor_geo;
        self.set_tilejson_url(Some(format!("memory://shore/{bridge}")));
        self.tilejson_requested = true;
        self.mask.insert_tile(WATER_TILE_ZOOM, x, y, tile.mask_64);
        self.queue_upload((x, y), tile);
        Ok(anchor)
    }
}

#[test]
fn inactive_slots_drain_sync_without_taking_the_active_water_list() -> Result<(), &'static str> {
    let mut manager = OsmWaterManager::new(None);
    let anchor_geo = manager.install_test_shore(false)?;
    let (_, gpu_id, _) = manager.pending_uploads.front().ok_or("expected upload")?;
    manager.drawn.push(DrawnWaterTile {
        gpu_id: *gpu_id,
        anchor_geo,
        patch: WaterPatch {
            start: 0,
            end: 3,
            inland_sample: Some(anchor_geo),
        },
        elevation_m: None,
    });
    manager.pending_evictions.push(91);
    let inactive = manager.take_gpu_sync(false);
    assert!(inactive.drawn.is_empty());
    assert!(inactive.clear);
    assert_eq!(inactive.evictions, vec![91]);
    assert_eq!(inactive.uploads.len(), 1);
    let active = manager.take_gpu_sync(true);
    assert_eq!(active.drawn.len(), 1);
    assert!(!active.clear && active.evictions.is_empty() && active.uploads.is_empty());
    assert_eq!(active.generation, inactive.generation);
    manager.set_tilejson_url(None);
    let disabled = manager.take_gpu_sync(false);
    assert!(disabled.clear && disabled.drawn.is_empty());
    assert_ne!(disabled.generation, inactive.generation);
    Ok(())
}
