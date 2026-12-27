//! Buildings on the terrain in view. Each tile is set on the ground once, on the processor, and
//! again when a finer height map arrives.

use super::{
    places::Places,
    scatter::View,
    surface::{Revision, Surface, globe},
};
use crate::{
    ConformalFrameStamp,
    towns::{Level, RANGE_M, TOWN_ZOOM, Town},
    water::Towns,
};
use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use maplibre::{
    coords::{WorldTileCoords, ZoomLevel},
    render::Renderer,
    tcs::tiles::Tiles,
    terrain::TerrainCoverageIndex,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Weak},
};

/// Shadows of buildings end with the map of the sun, 475 m from the eye.
const SHADOW_M: f64 = 620.0;
/// Parts of a tile along each side. Each part stands on the finest height map loaded for it, as
/// the terrain in view does. Near the eye the coarser maps are not loaded.
const PARTS: usize = 4;
const PART_ZOOM: u8 = TOWN_ZOOM + 2;
/// A foot reaches this far into the ground, so that no gap opens on a coarser terrain mesh.
const SUNK_M: f64 = 1.5;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct Vertex {
    position: [f32; 3],
    /// Metres along the wall and above the ground in the middle of the building.
    face: [f32; 2],
    paint: [u8; 4],
}

pub(super) const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4],
};

/// The buildings of one tile on their ground.
struct Raised {
    town: Weak<Town>,
    ground: Vec<Option<Revision>>,
    touched: u64,
    origin: DVec3,
    reach: f64,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

/// The tiles around all eyes.
#[derive(Default)]
pub(super) struct Streets {
    raised: BTreeMap<(u32, u32), Raised>,
    frame: u64,
}

/// The tiles that one eye sees.
#[derive(Default)]
pub(super) struct Quarter {
    pub(super) places: Places,
    tiles: Vec<Tile>,
}

struct Tile {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    in_view: bool,
    casts: bool,
}

impl Quarter {
    pub(super) fn clear(&mut self) {
        self.tiles.clear();
        self.places.clear();
    }

    pub(super) fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub(super) fn casts_shadows(&self) -> bool {
        self.tiles.iter().any(|tile| tile.casts)
    }

    /// Expects the pipeline and the illumination in group 0.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, shadows: bool) {
        for (index, tile) in (0_u32..).zip(&self.tiles) {
            if !(if shadows { tile.casts } else { tile.in_view }) {
                continue;
            }
            self.places.select(pass, index);
            pass.set_vertex_buffer(0, tile.vertices.slice(..));
            pass.set_index_buffer(tile.indices.slice(..), wgpu::IndexFormat::Uint32);
            let count = tile.indices.size() / size_of::<u32>() as u64;
            pass.draw_indexed(0..count as u32, 0, 0..1);
        }
    }
}

impl Streets {
    /// Bring the tiles up to date, one each frame, and list those that this eye
    /// needs.
    pub(super) fn prepare(
        &mut self,
        stamp: &ConformalFrameStamp,
        towns: &Towns,
        (cover, tiles): (&TerrainCoverageIndex, &Tiles),
        renderer: &Renderer,
        quarter: &mut Quarter,
    ) {
        quarter.clear();
        if stamp.anchor.altitude_msl_m > super::MAX_ALTITUDE_M {
            self.raised.clear();
            return;
        }
        let view = View::new(stamp);
        let radius = view.radius;
        self.frame = self.frame.wrapping_add(1);
        let mut budget = 1_u32;
        for (&key, town) in towns.wanted() {
            let ground = parts(key, |part| Surface::get(part, cover, tiles, radius));
            let current = self.raised.get_mut(&key).map(|raised| {
                raised.touched = self.frame;
                raised.stands_on(&ground) && raised.town.as_ptr() == Arc::as_ptr(town)
            });
            if current != Some(true) && budget > 0 && ground.iter().any(Option::is_some) {
                budget = 0;
                let mut raised = Raised::new(key, town, &ground, radius, renderer);
                raised.touched = self.frame;
                self.raised.insert(key, raised);
            }
        }
        let frame = self.frame;
        self.raised
            .retain(|_, raised| frame.wrapping_sub(raised.touched) < 3);
        for raised in self.raised.values().filter(|r| r.touched == frame) {
            let offset = view.place(raised.origin);
            let gap = f64::from(offset.length()) - raised.reach;
            let in_view =
                gap < RANGE_M && view.visible_depth(offset, raised.reach as f32).is_some();
            let casts = gap < SHADOW_M;
            if in_view || casts {
                quarter.places.push(view.local, offset);
                quarter.tiles.push(Tile {
                    vertices: raised.vertices.clone(),
                    indices: raised.indices.clone(),
                    in_view,
                    casts,
                });
            }
        }
    }
}

impl Raised {
    /// Whether the buildings still fit the ground. A part whose height map is gone for the
    /// moment keeps its buildings.
    fn stands_on(&self, ground: &[Option<Surface<'_>>]) -> bool {
        self.ground.iter().zip(ground).all(|parts| match parts {
            (Some(old), Some(new)) => old.matches(new),
            (None, Some(_)) => false,
            (_, None) => true,
        })
    }

    fn new(
        key: (u32, u32),
        town: &Arc<Town>,
        ground: &[Option<Surface<'_>>],
        radius: f64,
        renderer: &Renderer,
    ) -> Self {
        let origin = globe(on_world(key, [0.5, 0.5])) * radius;
        let (vertices, reach) = set_down(town, origin, |middle| {
            let surface = ground.get(part_of(middle)).copied().flatten()?;
            Some(move |at| surface.sample(on_world(key, at)))
        });
        let upload = |label, contents: &[u8], usage| {
            renderer.queue.create_buffer_init(
                &renderer.device,
                &wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage,
                },
            )
        };
        Self {
            town: Arc::downgrade(town),
            ground: ground
                .iter()
                .map(|part| part.as_ref().map(Surface::revision))
                .collect(),
            touched: 0,
            origin,
            reach,
            vertices: upload(
                "buildings",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: upload(
                "building indices",
                bytemuck::cast_slice(&town.indices),
                wgpu::BufferUsages::INDEX,
            ),
        }
    }
}

/// Look up each part of a tile, row by row.
fn parts<T>((x, y): (u32, u32), find: impl Fn(WorldTileCoords) -> Option<T>) -> Vec<Option<T>> {
    let side = PARTS as i32;
    (0..side * side)
        .map(|i| {
            find(WorldTileCoords {
                x: x as i32 * side + i % side,
                y: y as i32 * side + i / side,
                z: ZoomLevel::new(PART_ZOOM),
            })
        })
        .collect()
}

/// The number of the part that holds a point of the tile.
fn part_of(at: [f32; 2]) -> usize {
    let [column, row] = at.map(|v| ((v * PARTS as f32) as usize).min(PARTS - 1));
    row * PARTS + column
}

fn on_world((x, y): (u32, u32), [u, v]: [f64; 2]) -> [f64; 2] {
    let world = f64::from(1_u32 << TOWN_ZOOM);
    [(f64::from(x) + u) / world, (f64::from(y) + v) / world]
}

/// Give each corner its place from `origin`, and the largest distance from there. `terrain`
/// finds the ground under the middle of a building. That returns the place on the globe and the
/// height at a point of the tile. A building without ground shrinks to a point.
fn set_down<G: Fn([f64; 2]) -> (DVec3, f64)>(
    town: &Town,
    origin: DVec3,
    terrain: impl Fn([f32; 2]) -> Option<G>,
) -> (Vec<Vertex>, f64) {
    let mut out = Vec::with_capacity(town.corners.len());
    let mut reach = 0.0_f64;
    for house in &town.houses {
        let Some(corners) = town.corners.get(house.corners.clone()) else {
            continue;
        };
        let Some(ground) = terrain(house.middle) else {
            out.resize(out.len() + corners.len(), Vertex::zeroed());
            continue;
        };
        let (_, floor) = ground(house.middle.map(f64::from));
        let lowest = corners
            .iter()
            .filter(|corner| corner.level == Level::Foot)
            .map(|corner| ground(corner.at.map(f64::from)).1)
            .fold(floor, f64::min);
        for corner in corners {
            let (place, height) = ground(corner.at.map(f64::from));
            let above = match corner.level {
                Level::Foot => lowest - SUNK_M - floor,
                Level::Above(metres) => f64::from(metres),
            };
            let local = place + place.normalize_or_zero() * (floor + above - height) - origin;
            reach = reach.max(local.length());
            out.push(Vertex {
                position: local.as_vec3().to_array(),
                face: [corner.along, above as f32 * house.stretch],
                paint: corner.paint,
            });
        }
    }
    (out, reach)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::towns::Outline;

    #[test]
    fn houses_on_a_slope_have_a_level_roof_and_feet_in_the_ground() -> Result<(), &'static str> {
        let side = 1_600.0;
        let [w, n, e, s] = [800.0, 800.0, 840.0, 820.0].map(|v| v / side);
        let outline = Outline {
            exterior: vec![[w, n], [e, n], [e, s], [w, s]],
            holes: Vec::new(),
            height_m: 20.0,
            floor_m: 0.0,
            colour: None,
        };
        let town = Town::build(&[outline], side).ok_or("no house")?;
        let radius = 6_371_000.0;
        // Ground that rises one metre in four to the east.
        let ground = |[u, v]: [f64; 2]| {
            let height = u * side * 0.25;
            let up = DVec3::new((u - 0.5) * side / radius, (v - 0.5) * side / radius, 1.0);
            (up.normalize() * (radius + height), height)
        };
        let origin = ground([0.5, 0.5]).0;
        let (vertices, reach) = set_down(&town, origin, |_| Some(ground));
        assert_eq!(vertices.len(), town.corners.len());
        // From 200 m in the west to 210 m in the east, so the middle stands at 205 m.
        for (vertex, corner) in vertices.iter().zip(&town.corners) {
            let [x, y, z] = vertex.position.map(f64::from);
            assert!(x.hypot(y).hypot(z) <= reach + 1e-3);
            let height = origin.z + z - radius;
            let expected = match corner.level {
                Level::Foot => 200.0 - SUNK_M,
                Level::Above(metres) => 205.0 + f64::from(metres),
            };
            assert!((height - expected).abs() < 0.02, "{height} {expected}");
        }
        Ok(())
    }

    #[test]
    fn parts_run_row_by_row_and_a_house_without_ground_vanishes() -> Result<(), &'static str> {
        let found = parts((5, 9), Some);
        let last = found.last().copied().flatten().ok_or("no part")?;
        assert_eq!((found.len(), last.x, last.y), (16, 23, 39));
        assert_eq!(
            [[0.0, 0.0], [0.3, 0.0], [0.0, 0.3], [1.0, 1.0]].map(part_of),
            [0, 1, 4, 15]
        );

        let outline = |west: f64| Outline {
            exterior: vec![
                [west, 0.5],
                [west + 0.1, 0.5],
                [west + 0.1, 0.6],
                [west, 0.6],
            ],
            holes: Vec::new(),
            height_m: 20.0,
            floor_m: 0.0,
            colour: None,
        };
        let town = Town::build(&[outline(0.1), outline(0.7)], 1_600.0).ok_or("no houses")?;
        let ground = |[u, v]: [f64; 2]| (DVec3::new(u, v, 1.0) * 1_000.0, 0.0);
        let east = |[u, _]: [f32; 2]| (u > 0.5).then_some(ground);
        let (vertices, _) = set_down(&town, DVec3::Z * 1_000.0, east);
        let gone = vertices.iter().filter(|v| v.position == [0.0; 3]).count();
        assert_eq!(
            (vertices.len(), gone),
            (town.corners.len(), town.corners.len() / 2)
        );
        Ok(())
    }
}
