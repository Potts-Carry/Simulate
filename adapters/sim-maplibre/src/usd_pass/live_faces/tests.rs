use super::*;
use crate::UsdAircraftAsset;
use crate::tests::gpu::try_host_gpu;
use crate::usd_aircraft::baked_levels;
use maplibre::render::host_gpu::HostGpu;

mod cards;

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
        usage: wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    for mip in 0..mips {
        let size = [(side * 2) >> mip, side >> mip];
        let grey = vec![77; (size[0] * size[1] * 4) as usize];
        host.queue.write_rows(&texture, mip, [0, 0], size, &grey);
    }
    texture
}

/// Shows `face` on `texture` as a frame does: uploads what `shown` does not hold yet, and
/// averages the coarser levels.
fn show(host: &HostGpu, texture: &wgpu::Texture, face: &LiveFace, shown: &mut Shown) {
    let mut changes = Changes::default();
    changes.copy(&host.queue, texture, face, shown);
    let mut atlas = Atlas {
        texture: texture.clone(),
        levels: None,
    };
    let mut pipelines = Pipelines::default();
    atlas.finish(&host.device, &host.queue, &mut pipelines, &changes);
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
        show(&host, &texture, &face, &mut shown);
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
        show(&host, &grey, &face, &mut shown);
        for mip in 0..2 {
            assert!(
                read_level(&host, &grey, mip)
                    .iter()
                    .all(|px| *px == [77; 4])
            );
        }
    }
}

/// A picture with fine lines, soft shades and every byte in it.
fn drawing(seed: u32) -> Vec<u8> {
    let texel = |x: u32, y: u32| {
        let line = if (x + y / 3).is_multiple_of(7) {
            255
        } else {
            0
        };
        let noise = (x * 31 + y * 17 + seed).wrapping_mul(2_654_435_761) >> 24;
        [line, noise as u8, (x + seed) as u8, (y * 3) as u8]
    };
    (0..CELL)
        .flat_map(|y| (0..CELL).flat_map(move |x| texel(x, y)))
        .collect()
}

/// How far two pictures lie apart at most, in steps of 255.
fn apart(one: &[u8], other: &[u8]) -> u8 {
    assert_eq!(one.len(), other.len());
    let steps = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
    steps.max().expect("a picture")
}

/// Holds the face on the right of `texture` against the levels the processor averages for a
/// baked face. A level may be one step away from the mean of the one before it, as that
/// stands on the GPU. So from `picture` itself it may be one step away for each level.
fn assert_levels(host: &HostGpu, texture: &wgpu::Texture, picture: &[u8]) {
    let baked = baked_levels(CELL, picture);
    let mut finer: Option<Vec<u8>> = None;
    for (mip, baked) in (0..=CELL.trailing_zeros()).zip(&baked) {
        let side = CELL >> mip;
        let rows = read_level(host, texture, mip);
        let (left, right): (Vec<_>, Vec<_>) = rows
            .chunks_exact(side as usize * 2)
            .map(|row| row.split_at(side as usize))
            .unzip();
        let neighbour = left.concat();
        assert!(neighbour.iter().all(|px| *px == [77; 4]), "level {mip}");
        let shown = right.concat().as_flattened().to_vec();
        let steps = finer.map_or(0, |finer| apart(&shown, &baked_levels(side * 2, &finer)[1]));
        assert!(steps <= 1, "level {mip} is {steps} steps off its mean");
        let drift = apart(&shown, baked);
        assert!(u32::from(drift) <= mip, "level {mip} is {drift} steps off");
        finer = Some(shown);
    }
}

#[test]
fn the_gpu_averages_the_levels_as_the_processor_does() {
    let Some(host) = try_host_gpu() else {
        return;
    };
    let texture = atlas(&host, 0);
    let size = [texture.width(), texture.height()];
    let place = Place::of([0.5, 0.0, 0.5, 1.0], size).expect("right-hand cell");
    let mut shown = Shown {
        places: vec![place],
        copied: [0; BANDS],
    };
    let mut face = LiveFace::dark();
    let mut picture = drawing(1);
    face.redraw(0, &picture).expect("whole face");
    show(&host, &texture, &face, &mut shown);
    assert_levels(&host, &texture, &picture);

    // Two bands apart from each other change; the coarsest levels mix them with the others.
    let band_bytes = (CELL * LIVE_FACE_BAND_PX * 4) as usize;
    let other = drawing(9);
    for band in [3, 6] {
        let at = band * band_bytes..(band + 1) * band_bytes;
        picture[at.clone()].copy_from_slice(&other[at]);
    }
    face.redraw(0, &picture).expect("whole face");
    show(&host, &texture, &face, &mut shown);
    assert_levels(&host, &texture, &picture);
}

#[test]
fn a_stripe_reaches_every_level_on_which_its_face_has_whole_texels() {
    let stripe = Stripe {
        face: [768, 1536],
        side: 768,
        rows: [64, 192],
    };
    assert_eq!(stripe.on(0), Some([768, 1600, 768, 128]));
    assert_eq!(stripe.on(1), Some([384, 800, 384, 64]));
    assert_eq!(
        stripe.on(7),
        Some([6, 12, 6, 2]),
        "half a row above and below"
    );
    assert_eq!(stripe.on(8), Some([3, 6, 3, 1]));
    assert_eq!(stripe.on(9), None);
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
