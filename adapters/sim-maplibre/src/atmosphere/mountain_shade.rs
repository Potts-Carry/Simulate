//! Shadows of mountains over many kilometres, also of mountains outside the picture.
//!
//! Two square tables around the eye hold, for each place, how high the shade reaches there.
//! The passes that light the ground and the water compare a point's height with it. A table is
//! made off the drawing thread when the eye, the sun or the elevation tiles have changed.

mod ground;
mod sweep;
mod work;

use super::{AtmosphereQuality, SharedAtmosphereSlots, SlotAtmosphereFrame};
use ground::{Ground, Region, SIDE, Sources};
use maplibre::{
    context::MapContext,
    headless::ViewSlotId,
    render::eye_covering::CurrentViewSlot,
    tcs::{tiles::Tiles, world::World},
    terrain::TerrainCoverageIndex,
};
use std::{collections::BTreeMap, sync::Arc};
use sweep::Light;
use work::{Running, Shade, Task, Work};

/// Zooms of the map tiles that make up the wide and the near table.
const ZOOMS: [u8; 2] = [12, 14];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// Frames between two looks for new elevation tiles.
const LOOK_EVERY: u32 = 20;
/// Turn of the sun that is worth a new table, in radians. Shadows then move by less than a cell.
const SUN_STEP: f64 = 0.000_2;
/// The map's projection ends here.
const LAST_LATITUDE: f64 = 84.0;

/// What the shaders need to find a point in the tables.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct ShadePlaces {
    /// For the wide and the near table: the eye's place, tables per metre, and the height that
    /// the stored heights count from.
    tables: [[f32; 4]; 2],
    /// How fast the map's scale grows to the north (per metre), and 1 when there are tables.
    map: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<ShadePlaces>() == ShadePlaces::BYTES);

impl ShadePlaces {
    pub(super) const BYTES: usize = 48;

    fn new(eye: &Eye, regions: [Region; 2], base_m: f32) -> Self {
        let world_m = std::f64::consts::TAU * eye.radius_m * eye.lat.cos();
        Self {
            tables: regions.map(|region| {
                let [u, v] = region.locate(eye.at);
                let per_metre = 1.0 / (region.width() * world_m);
                [u as f32, v as f32, per_metre as f32, base_m]
            }),
            map: [(eye.lat.tan() / eye.radius_m) as f32, 1.0, 0.0, 0.0],
        }
    }
}

/// The eye on the map.
struct Eye {
    /// Web Mercator, 0 to 1 from the west and from the north.
    at: [f64; 2],
    lat: f64,
    radius_m: f64,
}

impl Eye {
    fn of(frame: &SlotAtmosphereFrame) -> Option<Self> {
        let anchor = frame.stamp.anchor;
        if !(anchor.lat_deg.abs() < LAST_LATITUDE && anchor.lon_deg.is_finite()) {
            return None;
        }
        let lat = anchor.lat_deg.to_radians();
        Some(Self {
            at: [
                (anchor.lon_deg / 360.0 + 0.5).rem_euclid(1.0),
                0.5 - lat.tan().asinh() / std::f64::consts::TAU,
            ],
            lat,
            radius_m: frame.stamp.render_body.radius_meters,
        })
    }

    /// Size of a table's cell on the ground.
    fn cell_m(&self, region: Region) -> f64 {
        region.width() / SIDE as f64 * std::f64::consts::TAU * self.radius_m * self.lat.cos()
    }
}

/// What the tables on the graphics card were made from.
struct Shown {
    grounds: [Arc<Ground>; 2],
    sun: glam::DVec3,
    base_m: f32,
}

struct Tables {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    shown: Option<Shown>,
    running: Option<Running>,
    places: ShadePlaces,
    frames: u32,
}

impl Tables {
    fn new(device: &wgpu::Device) -> Self {
        let texture = create_texture(device, SIDE as u32);
        Self {
            view: view(&texture),
            texture,
            shown: None,
            running: None,
            places: ShadePlaces::default(),
            frames: 0,
        }
    }

    fn update(
        &mut self,
        frame: &SlotAtmosphereFrame,
        cover: &TerrainCoverageIndex,
        tiles: &Tiles,
        queue: &wgpu::Queue,
    ) {
        self.places = ShadePlaces::default();
        let sun = frame.sun_enu.normalize_or(glam::DVec3::Z);
        let (Some(eye), Some(light)) = (Eye::of(frame), Light::new(sun.to_array())) else {
            self.running = None;
            self.shown = None;
            return;
        };
        if let Some(shade) = self.running.as_mut().and_then(Running::poll) {
            self.running = None;
            self.upload(queue, &shade);
            self.shown = Some(Shown {
                grounds: shade.grounds,
                sun: shade.sun,
                base_m: shade.base_m,
            });
        }
        let look = self.frames.is_multiple_of(LOOK_EVERY);
        self.frames = self.frames.wrapping_add(1);
        if self.running.is_none()
            && let Some(work) = self.next_work(&eye, sun, light, look.then_some((cover, tiles)))
        {
            self.running = Running::start(work);
        }
        if let Some(shown) = &self.shown {
            let regions = shown.grounds.each_ref().map(|ground| ground.region);
            // After a jump the old tables lie elsewhere. The shader finds nothing in them.
            self.places = ShadePlaces::new(&eye, regions, shown.base_m);
        }
    }

    /// Work for new tables, if the shown ones are out of date.
    fn next_work(
        &self,
        eye: &Eye,
        sun: glam::DVec3,
        light: Light,
        look: Option<(&TerrainCoverageIndex, &Tiles)>,
    ) -> Option<Work> {
        let turned = self
            .shown
            .as_ref()
            .is_none_or(|shown| shown.sun.distance(sun) > SUN_STEP);
        let mut changed = turned;
        let mut tasks = Vec::with_capacity(ZOOMS.len());
        for (i, zoom) in ZOOMS.into_iter().enumerate() {
            let known = self.shown.as_ref().and_then(|shown| shown.grounds.get(i));
            let region = known
                .map(|ground| ground.region)
                .filter(|region| region.serves(eye.at))
                .unwrap_or_else(|| Region::around(eye.at, zoom));
            let known = known.filter(|ground| ground.region == region);
            let sources = look.map(|(cover, tiles)| Sources::gather(region, cover, tiles));
            let task = match (known, sources) {
                (Some(ground), None) => Task::Known(Arc::clone(ground)),
                (Some(ground), Some(sources)) if ground.version == sources.version => {
                    Task::Known(Arc::clone(ground))
                }
                // The eye has moved on. Wait for the next look at the elevation tiles.
                (None, None) => return None,
                (_, Some(sources)) => {
                    if i == 0 && sources.is_empty() {
                        return None;
                    }
                    changed = true;
                    Task::read(sources)
                }
            };
            tasks.push((task, eye.cell_m(region)));
        }
        let tasks: [_; 2] = tasks.try_into().ok()?;
        changed.then(|| Work::new(tasks, sun, light, eye.radius_m))
    }

    fn upload(&self, queue: &wgpu::Queue, shade: &Shade) {
        for (layer, texels) in (0..).zip(&shade.texels) {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(texels),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIDE as u32 * 4),
                    rows_per_image: Some(SIDE as u32),
                },
                wgpu::Extent3d {
                    width: SIDE as u32,
                    height: SIDE as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}

/// The tables of every view, kept in the map's world.
#[derive(Default)]
pub(super) struct MountainShade {
    slots: BTreeMap<ViewSlotId, Tables>,
    empty: Option<wgpu::TextureView>,
}

/// Prepare-stage system. Runs before the atmosphere's uniforms are written.
pub(super) fn prepare(ctx: &mut MapContext, frames: &SharedAtmosphereSlots) {
    let Some(slot) = ctx
        .world
        .resources
        .get::<CurrentViewSlot>()
        .and_then(|current| current.0)
    else {
        return;
    };
    let frame = frames
        .try_borrow()
        .ok()
        .and_then(|frames| frames.get(&slot).copied())
        .filter(|f| f.atmosphere_enabled && f.weather.quality == AtmosphereQuality::High);
    let device = &ctx.renderer.device;
    let resources = &mut ctx.world.resources;
    if let Some(shade) = resources.get_mut::<MountainShade>() {
        shade.empty.get_or_insert_with(|| empty(device));
    }
    let Some((shade, cover)) = resources.query_mut::<(&mut MountainShade, &TerrainCoverageIndex)>()
    else {
        return;
    };
    let Some(frame) = frame else {
        shade.slots.remove(&slot);
        return;
    };
    shade
        .slots
        .entry(slot)
        .or_insert_with(|| Tables::new(device))
        .update(&frame, cover, &ctx.world.tiles, ctx.renderer.queue.inner());
}

/// Where the tables of a view lie this frame.
pub(super) fn places(world: &World, slot: ViewSlotId) -> ShadePlaces {
    world
        .resources
        .get::<MountainShade>()
        .and_then(|shade| shade.slots.get(&slot))
        .map(|tables| tables.places)
        .unwrap_or_default()
}

/// The tables of a view, or an empty one that no shader reads.
pub(crate) fn tables(world: &World, slot: ViewSlotId) -> Option<&wgpu::TextureView> {
    let shade = world.resources.get::<MountainShade>()?;
    shade
        .slots
        .get(&slot)
        .map(|tables| &tables.view)
        .or(shade.empty.as_ref())
}

/// A stand-in for a view without tables.
pub(crate) fn empty(device: &wgpu::Device) -> wgpu::TextureView {
    view(&create_texture(device, 1))
}

/// Layout of the tables in a bind group.
pub(crate) fn layout(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

fn create_texture(device: &wgpu::Device, side: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("mountain shade"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: ZOOMS.len() as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests;
