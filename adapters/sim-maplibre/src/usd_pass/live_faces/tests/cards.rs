//! Pictures that are on the graphics card already.

use wgpu::{TextureFormat, TextureUsages};

use super::*;
use crate::tests::gpu::try_other_device;
use crate::usd_aircraft::{faces_of, tiles_of};

const SIZE: [u32; 2] = [1280, 768];

/// A flat picture's descriptor, of the size of the main screen.
fn flat(format: TextureFormat, usage: TextureUsages) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("a maker's picture"),
        size: wgpu::Extent3d {
            width: SIZE[0],
            height: SIZE[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    }
}

/// A picture with fine lines, soft shades and every byte in it, as RGBA.
fn picture(seed: u32) -> Vec<u8> {
    let whole = drawing(seed);
    let row = |y: u32| {
        let at = (y * CELL * 4) as usize;
        let row = &whole[at..at + (CELL * 4) as usize];
        row.iter().chain(row).copied().take(SIZE[0] as usize * 4)
    };
    (0..SIZE[1]).flat_map(row).collect()
}

/// `rgba` as a texture of `format` with the same colours in its bytes.
fn on_card(host: &HostGpu, format: TextureFormat, rgba: &[u8]) -> wgpu::Texture {
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let texture = host.device.create_texture(&flat(format, usage));
    let mut bytes = rgba.to_vec();
    if format.remove_srgb_suffix() == TextureFormat::Bgra8Unorm {
        bytes
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|px| px.swap(0, 2));
    }
    host.queue.write_rows(&texture, 0, [0, 0], SIZE, &bytes);
    texture
}

/// The right-hand cell of `atlas` with nothing copied yet.
fn right_of(atlas: &wgpu::Texture) -> Shown {
    let size = [atlas.width(), atlas.height()];
    let place = Place::of([0.5, 0.0, 0.5, 1.0], size).expect("right-hand cell");
    Shown {
        places: vec![place],
        copied: [0; BANDS],
    }
}

/// A face of its own atlas, starting `dropped` levels below the finest, all levels.
fn drawn(host: &HostGpu, dropped: u32, face: &LiveFace) -> Vec<Vec<[u8; 4]>> {
    let atlas = atlas(host, dropped);
    show(host, &atlas, face, &mut right_of(&atlas));
    let levels = 0..atlas.mip_level_count();
    levels.map(|mip| read_level(host, &atlas, mip)).collect()
}

/// Holds `shown` against the levels `expected` of the same picture in memory. The finest one
/// may be a step away. The others are averaged from it in the same pass as for a picture in
/// memory, which rounds once more on each level.
fn assert_alike(expected: &[Vec<[u8; 4]>], shown: &[Vec<[u8; 4]>], what: &str) {
    assert_eq!(expected.len(), shown.len());
    let colours = |level: &[[u8; 4]]| -> Vec<u8> {
        let colours = level.iter().flat_map(|px| [px[0], px[1], px[2]]);
        colours.collect()
    };
    for (mip, (expected, shown)) in expected.iter().zip(shown).enumerate() {
        let steps = apart(&colours(expected), &colours(shown));
        assert!(
            usize::from(steps) <= 1 + mip,
            "{what}, level {mip}: {steps} steps"
        );
    }
}

#[test]
fn a_picture_on_the_card_is_drawn_as_the_same_picture_in_memory() {
    let Some(host) = try_host_gpu() else {
        return;
    };
    let rgba = picture(1);
    let formats = [
        TextureFormat::Rgba8UnormSrgb,
        TextureFormat::Bgra8UnormSrgb,
        TextureFormat::Rgba8Unorm,
        TextureFormat::Bgra8Unorm,
    ];
    let cards = formats.map(|format| on_card(&host, format, &rgba));
    let faces = faces_of(SIZE, &rgba).expect("faces");
    assert_eq!(faces.len(), 4);
    assert!(tiles_of(SIZE).eq(faces.iter().map(|(tile, _)| *tile)));
    for (tile, rgba) in &faces {
        let mut in_memory = LiveFace::dark();
        in_memory.redraw(0, rgba).expect("whole face");
        for dropped in [0, 1] {
            let expected = drawn(&host, dropped, &in_memory);
            for texture in &cards {
                assert_eq!(unfit(&host.device, texture), None);
                let mut face = LiveFace::dark();
                face.show(Card {
                    texture: texture.clone(),
                    tile: *tile,
                });
                let shown = drawn(&host, dropped, &face);
                let what = format!("{:?} {tile:?} {dropped}", texture.format());
                assert_alike(&expected, &shown, &what);
            }
        }
    }
}

#[test]
fn a_face_changes_between_the_card_and_memory() {
    let Some(host) = try_host_gpu() else {
        return;
    };
    let atlas = atlas(&host, 0);
    let mut shown = right_of(&atlas);
    let mut face = LiveFace::dark();
    let teal = [10, 150, 130, 255].repeat((CELL * CELL) as usize);
    face.redraw(0, &teal).expect("whole face");
    show(&host, &atlas, &face, &mut shown);
    let before = read_level(&host, &atlas, 0);

    let card = Card {
        texture: on_card(&host, TextureFormat::Rgba8UnormSrgb, &picture(1)),
        tile: [0, 0],
    };
    face.show(card.clone());
    show(&host, &atlas, &face, &mut shown);
    let lit = read_level(&host, &atlas, 0);
    assert_ne!(lit, before);

    // Its owner draws on the texture; the face follows when it is told to.
    host.queue
        .write_rows(&card.texture, 0, [0, 0], SIZE, &picture(9));
    show(&host, &atlas, &face, &mut shown);
    assert_eq!(read_level(&host, &atlas, 0), lit);
    face.show(card);
    show(&host, &atlas, &face, &mut shown);
    assert_ne!(read_level(&host, &atlas, 0), lit);

    // What memory had before is compared with nothing the card has drawn over it.
    face.redraw(0, &teal).expect("whole face");
    show(&host, &atlas, &face, &mut shown);
    assert_eq!(read_level(&host, &atlas, 0), before);
}

#[test]
fn a_texture_that_cannot_be_drawn_from_is_refused_and_not_bound() {
    let Some((host, other)) = try_host_gpu().zip(try_other_device()) else {
        return;
    };
    let (rgba, bound) = (
        TextureFormat::Rgba8UnormSrgb,
        TextureUsages::TEXTURE_BINDING,
    );
    let why = |device: &wgpu::Device, desc: &wgpu::TextureDescriptor<'_>| {
        unfit(&host.device, &device.create_texture(desc))
    };
    assert_eq!(why(&host.device, &flat(rgba, bound)), None);
    let elsewhere = why(&other, &flat(rgba, bound)).expect("of another device");
    assert!(elsewhere.contains("evice"), "{elsewhere}");
    let deep = flat(TextureFormat::Rgba16Float, bound);
    assert!(why(&host.device, &deep).expect("deep").contains("format"));
    let sealed = flat(rgba, TextureUsages::COPY_DST);
    let sealed = why(&host.device, &sealed).expect("not to be read");
    assert!(sealed.contains("TEXTURE_BINDING"));
    let mut stack = flat(rgba, bound);
    stack.size.depth_or_array_layers = 2;
    assert!(why(&host.device, &stack).expect("stack").contains("flat"));
    let gone = host.device.create_texture(&flat(rgba, bound));
    gone.destroy();
    assert!(unfit(&host.device, &gone).is_some());
}

/// The scene keeps what it was given, and its owner may destroy that at any time.
#[test]
fn a_texture_destroyed_later_leaves_the_face_as_it_was() {
    let Some(host) = try_host_gpu() else {
        return;
    };
    let atlas = atlas(&host, 0);
    let mut face = LiveFace::dark();
    let texture = on_card(&host, TextureFormat::Rgba8UnormSrgb, &picture(1));
    face.show(Card {
        texture: texture.clone(),
        tile: [0, 0],
    });
    texture.destroy();
    show(&host, &atlas, &face, &mut right_of(&atlas));
    let level = read_level(&host, &atlas, 0);
    assert!(level.iter().all(|px| *px == [77; 4]));
}
