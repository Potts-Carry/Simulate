//! A two-by-two ring of land-cover tiles around an eye. The shader uses a
//! repeating sampler, so entering a new tile never moves existing texels.

use super::{COVER_SIDE, LandCover};
use crate::{ConformalFrameStamp, water::WATER_TILE_ZOOM};
use maplibre::render::Renderer;
use std::sync::{Arc, Weak};

type Key = (u32, u32);
const WORLD: i32 = 1 << WATER_TILE_ZOOM;
const SIDE: u32 = COVER_SIDE as u32;

#[derive(Default)]
pub(crate) struct Atlas {
    view: Option<wgpu::TextureView>,
    sources: [Option<Weak<LandCover>>; 4],
    pub(crate) active: bool,
}

fn grid(lat_deg: f64, lon_deg: f64) -> [f64; 2] {
    let lat = lat_deg.clamp(-85.051128, 85.051128).to_radians();
    [
        (lon_deg / 360.0 + 0.5).rem_euclid(1.0),
        0.5 - lat.tan().asinh() / std::f64::consts::TAU,
    ]
    .map(|v| v * f64::from(WORLD))
}

pub(crate) fn projection(stamp: &ConformalFrameStamp) -> [f32; 4] {
    let a = stamp.anchor;
    let [x, y] = grid(a.lat_deg, a.lon_deg).map(|v| (v / 2.0).fract() as f32);
    let width = stamp.render_body.radius_meters
        * std::f64::consts::TAU
        * a.lat_deg.to_radians().cos().max(0.08)
        / f64::from(WORLD);
    let scale = (0.5 / width) as f32;
    [x, y, scale, -scale]
}

fn keys([x, y]: [f64; 2]) -> [Key; 4] {
    let start = |v: f64| v.round() as i32 - 1;
    let axis = |lo: i32, p: i32| (lo + (p - lo).rem_euclid(2)).rem_euclid(WORLD) as u32;
    std::array::from_fn(|i| (axis(start(x), i as i32 % 2), axis(start(y), i as i32 / 2)))
}

fn rgba(tile: Option<&LandCover>) -> Vec<[u8; 4]> {
    let mut pixels = vec![[0; 4]; COVER_SIDE * COVER_SIDE];
    if let Some(tile) = tile {
        for (lane, plane) in tile.materials.iter().enumerate() {
            for (&word, block) in plane.0.iter().zip(pixels.as_chunks_mut::<64>().0) {
                let mut occupied = word;
                while occupied != 0 {
                    let bit = occupied.trailing_zeros() as usize;
                    if let Some(dst) = block.get_mut(bit).and_then(|p| p.get_mut(lane)) {
                        *dst = 255;
                    }
                    occupied &= occupied - 1;
                }
            }
        }
    }
    pixels
}

impl Atlas {
    pub(crate) fn view(&self) -> Option<&wgpu::TextureView> {
        self.view.as_ref().filter(|_| self.active)
    }

    pub(crate) fn sync(
        &mut self,
        renderer: &Renderer,
        stamp: &ConformalFrameStamp,
        tiles: &super::TileSet,
    ) {
        let a = stamp.anchor;
        let addresses = keys(grid(a.lat_deg, a.lon_deg));
        let materials = addresses.map(|key| tiles.get(&key).filter(|t| t.has_materials()));
        self.active = a.lat_deg.abs() < 85.05 && materials.iter().any(Option::is_some);
        if !self.active {
            return;
        }
        let view = self.view.get_or_insert_with(|| texture(&renderer.device));
        for ((source, tile), (x, y)) in self.sources.iter_mut().zip(materials).zip(addresses) {
            let fresh = tile.map(Arc::downgrade);
            match (source.as_ref(), fresh.as_ref()) {
                (None, None) => continue,
                (Some(old), Some(new)) if old.ptr_eq(new) => continue,
                _ => {}
            }
            *source = fresh;
            let data = rgba(tile.map(Arc::as_ref));
            renderer.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: view.texture(),
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: (x % 2) * SIDE,
                        y: (y % 2) * SIDE,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&data),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIDE * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
}

fn texture(device: &wgpu::Device) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("terrain material coverage"),
            size: wgpu::Extent3d {
                width: 2 * SIDE,
                height: 2 * SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_longitude_does_not_readdress_the_atlas() {
        let west = keys(grid(15.0, -179.999999));
        let east = keys(grid(15.0, 179.999999));
        assert_eq!(west, east);
        for (i, (x, y)) in east.into_iter().enumerate() {
            assert!(x == 0 || x == WORLD as u32 - 1);
            assert_eq!(i as u32, x % 2 + 2 * (y % 2));
        }
    }

    #[test]
    fn ice_and_grass_pack_into_separate_channels() -> Result<(), &'static str> {
        let area = super::super::CoverArea {
            extent: 1.0,
            rings: vec![vec![[0., 0.], [0.5, 0.], [0.5, 1.], [0., 1.]]],
        };
        let regions = std::slice::from_ref(&area);
        let tile = LandCover::from_areas(&[], [&[], regions, &[], regions], |_, _| {})
            .ok_or("missing material")?;
        assert!(!tile.has_trees());
        let data = rgba(Some(&tile));
        for row in data.as_chunks::<COVER_SIDE>().0 {
            assert_eq!(row.first(), Some(&[0, 255, 0, 255]));
            assert_eq!(row.last(), Some(&[0, 0, 0, 0]));
        }
        Ok(())
    }
}
