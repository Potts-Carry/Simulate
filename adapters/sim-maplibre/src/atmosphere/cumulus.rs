//! Cumulus clouds grown in a fluid simulation and placed on the globe.
//!
//! The volume holds the distance to the surface of one cloud at five ages. The table around
//! each viewer says which of them stand where, how large and at what bearing.
//!
//! `tools/grow_cumulus.py` runs the simulation and writes the volume.

use std::io::Read;

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use wgpu::util::{DeviceExt, TextureDataOrder};

mod cells;
mod foot;
mod table;

use cells::Sky;
use table::{LAYERS, SIDE, Table};

/// Sizes of the volume, each half as large as the one before. Distant clouds read the
/// small ones, which keeps neighbouring rays close together in memory.
const SIZES: u32 = 4;

/// Ages of the simulated cloud.
const STAGES: usize = 5;

#[cfg(not(target_arch = "wasm32"))]
const ASSET: &[u8] = include_bytes!("../../assets/cumulus.bin");
// Download size matters more in a browser, which keeps the clouds made of noise.
#[cfg(target_arch = "wasm32")]
const ASSET: &[u8] = &[];

/// Measurements of the simulated cloud at one age and natural size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stage {
    first_level: u32,
    levels: u32,
    level_m: f32,
    top_m: f32,
    area_m2: f32,
    reach_m: f32,
}

struct Grown {
    size: [u32; 3],
    stages: [Stage; STAGES],
    texels: Vec<u8>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn word(&mut self) -> Option<[u8; 4]> {
        let (word, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(*word)
    }

    fn whole(&mut self) -> Option<u32> {
        self.word().map(u32::from_le_bytes)
    }

    fn real(&mut self) -> Option<f32> {
        self.word().map(f32::from_le_bytes)
    }
}

impl Grown {
    // The file stores each channel by itself as differences between neighbours.
    fn parse(file: &[u8]) -> Option<Self> {
        let mut reader = Reader(file);
        let known = reader.word()? == *b"CUMU";
        let width = reader.whole()?;
        if !known || reader.whole()? != STAGES as u32 {
            return None;
        }
        let mut stages = [Stage::default(); STAGES];
        for stage in &mut stages {
            *stage = Stage {
                first_level: reader.whole()?,
                levels: reader.whole()?,
                level_m: reader.real()?,
                top_m: reader.real()?,
                area_m2: reader.real()?,
                reach_m: reader.real()?,
            };
        }
        let levels = stages.iter().map(|s| s.levels).sum::<u32>();
        let count = (width * width * levels) as usize;
        if reader.whole()? as usize != 2 * count {
            return None;
        }
        let mut planes = Vec::with_capacity(2 * count);
        flate2::read::ZlibDecoder::new(reader.0)
            .take(2 * count as u64)
            .read_to_end(&mut planes)
            .ok()?;
        if planes.len() != 2 * count {
            return None;
        }
        for row in planes.chunks_exact_mut(width as usize) {
            row.iter_mut().fold(0_u8, |last, value| {
                *value = value.wrapping_add(last);
                *value
            });
        }
        let (distance, water) = planes.split_at_mut(count);
        foot::widen(distance, water, &stages, (width * width) as usize);
        let texels = distance.iter().zip(&*water).flat_map(|(&d, &w)| [d, w]);
        Some(Self {
            size: [width, width, levels],
            stages,
            texels: texels.collect(),
        })
    }
}

// Averages blocks of eight texels with two channels each.
fn halve([width, height, _]: [u32; 3], texels: &[u8]) -> Vec<u8> {
    let row = 2 * width as usize;
    let sheet = row * height as usize;
    let mut out = Vec::with_capacity(texels.len() / 8);
    for pair in texels.chunks_exact(2 * sheet) {
        let (low, high) = pair.split_at(sheet);
        for (a, b) in low.chunks_exact(2 * row).zip(high.chunks_exact(2 * row)) {
            let ((a, b), (c, d)) = (a.split_at(row), b.split_at(row));
            let [a, b, c, d] = [a, b, c, d].map(|r| r.as_chunks::<4>().0);
            for (((a, b), c), d) in a.iter().zip(b).zip(c).zip(d) {
                let sum = [a, b, c, d].into_iter().fold([4_u16; 2], |[x, y], texel| {
                    let [p, q, r, s] = texel.map(u16::from);
                    [x + p + r, y + q + s]
                });
                out.extend(sum.map(|v| (v / 8) as u8));
            }
        }
    }
    out
}

/// The simulated cloud on the GPU, shared by all views.
pub(crate) struct CumulusVolume {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    stages: Option<[Stage; STAGES]>,
}

impl Drop for CumulusVolume {
    fn drop(&mut self) {
        self.texture.destroy();
    }
}

impl CumulusVolume {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let limit = device.limits().max_texture_dimension_3d;
        let grown = Grown::parse(ASSET).filter(|g| g.size.iter().all(|&edge| edge <= limit));
        let (size, texels) = grown
            .as_ref()
            .map_or(([1; 3], &[0_u8; 2][..]), |g| (g.size, g.texels.as_slice()));
        let mip_level_count = if grown.is_some() { SIZES } else { 1 };
        let (mut edge, mut last, mut all) = (size, texels.to_vec(), texels.to_vec());
        for _ in 1..mip_level_count {
            last = halve(edge, &last);
            edge = edge.map(|n| n / 2);
            all.extend_from_slice(&last);
        }
        let [width, height, depth_or_array_layers] = size;
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("simulated cumulus"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers,
                },
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rg8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::MipMajor,
            &all,
        );
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            texture,
            stages: grown.map(|g| g.stages),
        }
    }
}

/// The volume and the table around one viewer, ready to bind.
pub(crate) struct CumulusMap {
    volume: wgpu::TextureView,
    table: wgpu::TextureView,
}

impl CumulusMap {
    /// Stands in where a view has no sky.
    pub(crate) fn empty(device: &wgpu::Device) -> Self {
        let volume = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("no simulated cumulus"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            volume: volume.create_view(&wgpu::TextureViewDescriptor::default()),
            table: list_view(&list_texture(device, wgpu::Extent3d::default())),
        }
    }

    pub(crate) fn entries(&self, binding: u32) -> [wgpu::BindGroupEntry<'_>; 2] {
        let entry = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        [
            entry(binding, &self.volume),
            entry(binding + 1, &self.table),
        ]
    }
}

pub(crate) fn layout(
    binding: u32,
    visibility: wgpu::ShaderStages,
) -> [wgpu::BindGroupLayoutEntry; 2] {
    let entry = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        },
        count: None,
    };
    [
        entry(
            binding,
            wgpu::TextureSampleType::Float { filterable: true },
            wgpu::TextureViewDimension::D3,
        ),
        entry(
            binding + 1,
            wgpu::TextureSampleType::Uint,
            wgpu::TextureViewDimension::D2Array,
        ),
    ]
}

fn list_texture(device: &wgpu::Device, size: wgpu::Extent3d) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cumulus around a viewer"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg32Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn list_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// The part of the cloud field that points a shader at the table.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(super) struct CumulusRows {
    /// Index of the layer in the table, then padding.
    pub(super) deck: [f32; 4],
    pub(super) east: [f32; 4],
    pub(super) north: [f32; 4],
}

impl Default for CumulusRows {
    fn default() -> Self {
        Self {
            deck: [-1.0, 0.0, 0.0, 0.0],
            east: [0.0; 4],
            north: [0.0; 4],
        }
    }
}

/// Where a viewer looks for cumulus. The air carries the clouds, so `centre` drifts upwind.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lookout {
    /// Viewer relative to the centre of the planet, in the frame of the drifting air.
    pub(super) centre: DVec3,
    /// East, north and up at the real viewer.
    pub(super) basis: [DVec3; 3],
    pub(super) planet_m: f64,
}

/// The clouds around one viewer.
pub(crate) struct CumulusTable {
    pub(crate) map: CumulusMap,
    texture: wgpu::Texture,
    table: Option<Table>,
}

impl Drop for CumulusTable {
    fn drop(&mut self) {
        self.texture.destroy();
    }
}

impl CumulusTable {
    pub(super) fn new(device: &wgpu::Device, volume: &CumulusVolume) -> Self {
        let texture = list_texture(
            device,
            wgpu::Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: LAYERS,
            },
        );
        Self {
            map: CumulusMap {
                volume: volume.view.clone(),
                table: list_view(&texture),
            },
            texture,
            table: None,
        }
    }

    /// Refreshes the table when the viewer or the weather has moved on.
    pub(super) fn follow(
        &mut self,
        queue: &wgpu::Queue,
        volume: &CumulusVolume,
        lookout: &Lookout,
        decks: &[[f32; 4]],
    ) -> CumulusRows {
        let layer = decks.iter().zip(0_u8..).find_map(|(deck, index)| {
            let &[cover, base, top, kind] = deck;
            (kind == 1.0 && cover > 0.0).then_some((index, cover, top - base))
        });
        let (Some(stages), Some((index, cover, depth_m))) = (volume.stages, layer) else {
            return CumulusRows::default();
        };
        // Ignore changes too small to see.
        let sky = Sky {
            cover: (cover * 200.0).round() / 200.0,
            depth_m: (depth_m / 20.0).round() * 20.0,
        };
        let place = lookout.centre.normalize_or(DVec3::Z);
        let current = self
            .table
            .take()
            .filter(|table| table.serves(place, lookout.planet_m, sky));
        let table = current.unwrap_or_else(|| {
            let table = Table::new(place, lookout.planet_m, sky, stages);
            self.upload(queue, &table);
            table
        });
        let [east, north] = table.rows(lookout.basis, lookout.centre);
        self.table = Some(table);
        CumulusRows {
            deck: [f32::from(index), 0.0, 0.0, 0.0],
            east,
            north,
        }
    }

    fn upload(&self, queue: &wgpu::Queue, table: &Table) {
        queue.write_texture(
            self.texture.as_image_copy(),
            bytemuck::cast_slice(&table.texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8 * SIDE),
                rows_per_image: Some(SIDE),
            },
            self.texture.size(),
        );
    }
}

// East, north and up at a place on the globe.
fn axes(up: DVec3) -> [DVec3; 3] {
    let east = DVec3::Z.cross(up).normalize_or(DVec3::X);
    [east, up.cross(east), up]
}

#[cfg(test)]
mod tests;
