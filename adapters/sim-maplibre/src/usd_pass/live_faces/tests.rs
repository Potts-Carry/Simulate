use super::*;
use crate::UsdAircraftAsset;
use crate::tests::gpu::try_host_gpu;
use maplibre::render::host_gpu::HostGpu;

const CELL: u32 = LIVE_FACE_PX;

/// An atlas of two cells side by side, every level cleared to grey, starting
/// `dropped` levels below the finest.
fn atlas(host: &HostGpu, dropped: u32) -> wgpu::Texture {
    let side = CELL >> dropped;
    let mips = side.trailing_zeros() + 1;
    let texture = host.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("two faces"),
        size: wgpu::Extent3d {
            width: side * 2,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    for mip in 0..mips {
        let size = [(side * 2) >> mip, side >> mip];
        let grey = vec![77; (size[0] * size[1] * 4) as usize];
        host.queue.write_rows(&texture, mip, [0, 0], size, &grey);
    }
    texture
}

/// Level `mip` of `texture` as tightly packed rows.
fn read_level(host: &HostGpu, texture: &wgpu::Texture, mip: u32) -> Vec<[u8; 4]> {
    let (width, height) = (texture.width() >> mip, texture.height() >> mip);
    let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = host.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("level"),
        size: u64::from(stride * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = host.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            mip_level: mip,
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    host.queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |mapped| mapped.expect("mapped"));
    host.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let raw = buffer.get_mapped_range(..).expect("range").to_vec();
    raw.chunks_exact(stride as usize)
        .flat_map(|row| row.as_chunks::<4>().0.iter().take(width as usize).copied())
        .collect()
}

#[test]
fn a_changed_band_replaces_the_baked_face_on_every_mip_level() {
    let Some(host) = try_host_gpu() else {
        return;
    };
    let teal = [10, 150, 130, 255];
    let mut face = LiveFace::dark();
    let picture = teal.repeat((CELL * CELL) as usize);
    face.redraw(0, &picture).expect("whole face");
    for dropped in [0, 1] {
        let texture = atlas(&host, dropped);
        let size = [texture.width(), texture.height()];
        let place = Place::of([0.5, 0.0, 0.5, 1.0], size).expect("right-hand cell");
        assert_eq!(place.dropped, dropped);
        let mut shown = Shown {
            places: vec![place],
            copied: [0; BANDS],
        };
        copy_changed(&host.queue, &texture, &face, &mut shown);
        assert_eq!(shown.copied, face.revisions());
        for mip in 0..texture.mip_level_count() {
            let width = (texture.width() >> mip) as usize;
            for (at, texel) in read_level(&host, &texture, mip).into_iter().enumerate() {
                let expected = if at % width < width / 2 {
                    [77; 4]
                } else {
                    teal
                };
                assert_eq!(texel, expected, "texel {at} of level {mip}");
            }
        }
        // A second pass has nothing left to copy.
        let grey = atlas(&host, dropped);
        copy_changed(&host.queue, &grey, &face, &mut shown);
        assert!(read_level(&host, &grey, 0).iter().all(|px| *px == [77; 4]));
    }
}

#[test]
fn a_face_that_is_not_a_whole_cell_is_not_a_live_face() {
    let atlas = [3072, 1536];
    let cell = [0.25, 0.5, 0.25, 0.5];
    assert_eq!(
        Place::of(cell, atlas),
        Some(Place {
            origin: [768, 768],
            dropped: 0
        })
    );
    for rect in [
        [0.25, 0.5, 0.25, 0.1],
        [0.1, 0.5, 0.25, 0.5],
        [0.25, 0.5, 0.0, 0.0],
        [0.0, 0.0, 1.0, 1.0],
    ] {
        assert_eq!(Place::of(rect, atlas), None, "{rect:?}");
    }
}

#[test]
fn the_orion_carries_three_radar_scopes_the_radar_can_draw_on() {
    let asset = UsdAircraftAsset::wp3d_shared().expect("WP-3D");
    let (width, height) = asset.display_atlas().expect("atlas").size();
    let faces = asset.parts().iter().filter_map(live_place);
    let places: Vec<_> = faces
        .filter(|(name, _)| *name == "weather_radar_ppi")
        .map(|(_, uv_rect)| Place::of(uv_rect, [width, height]))
        .collect();
    assert_eq!(places.len(), 3, "flight deck and two cabin scopes");
    assert!(places.iter().all(Option::is_some), "{places:?}");
}
