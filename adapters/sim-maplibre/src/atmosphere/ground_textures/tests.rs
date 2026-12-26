use super::*;

const RADIUS_M: f64 = 6_371_008.8;

/// Read one level of one layer as bytes.
fn level(
    gpu: &maplibre::render::host_gpu::HostGpu,
    tiles: &wgpu::Texture,
    layer: u32,
    mip: u32,
) -> Vec<u8> {
    let side = SIDE >> mip;
    let row = (side * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * side),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: tiles,
            mip_level: mip,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |mapped| mapped.expect("mapped"));
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let bytes = buffer.get_mapped_range(..).expect("range");
    bytes
        .chunks(row as usize)
        .flat_map(|line| line[..side as usize * 4].to_vec())
        .collect()
}

fn mean(bytes: &[u8], lane: usize) -> f64 {
    let sum: f64 = bytes
        .iter()
        .skip(lane)
        .step_by(4)
        .map(|v| f64::from(*v))
        .sum();
    sum / (bytes.len() / 4) as f64
}

#[test]
fn the_bake_shader_validates() -> Result<(), Box<dyn std::error::Error>> {
    crate::tests::shader_math::validate_probe(BAKE_SHADER)
}

#[test]
fn both_shaders_and_the_grid_agree_on_the_size_of_a_tile() {
    let detail = include_str!("../ground_detail.wgsl");
    assert!(BAKE_SHADER.contains(&format!("TILE_M: f32 = {TILE_M:.1};")));
    assert!(detail.contains(&format!("GROUND_TILE_M: f32 = {TILE_M:.1};")));
    assert!(BAKE_SHADER.contains(&format!("SIDE: f32 = {SIDE}.0;")));
}

#[test]
fn a_step_over_the_ground_moves_the_grid_by_its_length() {
    for lat in [0.0, 39.7, -51.5, 68.0] {
        let [x, y, scale, _] = grid_at(lat, 7.0, RADIUS_M).map(f64::from);
        let turn = (10.0 / RADIUS_M).to_degrees();
        let [_, north, ..] = grid_at(lat + turn, 7.0, RADIUS_M).map(f64::from);
        let east = grid_at(lat, 7.0 + turn / lat.to_radians().cos(), RADIUS_M).map(f64::from)[0];
        let moved = |a: f64, b: f64| (b - a + 32.0).rem_euclid(WRAP_TILES) - 32.0;
        assert!(
            (moved(x, east) - 10.0 * scale).abs() < 1e-3,
            "east at {lat}"
        );
        assert!(
            (moved(y, north) - 10.0 * scale).abs() < 1e-3,
            "north at {lat}"
        );
        let size = 1.0 / (scale * TILE_M);
        assert!((0.8..1.25).contains(&size), "tile of {size} at {lat}");
    }
}

#[test]
fn the_tiles_repeat_without_a_seam_and_keep_the_mean_of_the_photograph() {
    let Some(gpu) = crate::tests::gpu::try_host_gpu() else {
        return;
    };
    let tiles = GroundTextures::new(&gpu.device, &gpu.queue);
    for layer in 0..LAYERS {
        let full = level(&gpu, &tiles.texture, layer, 0);
        let tone = mean(&full, 2) * 3.0 / 255.0;
        let hue = mean(&full, 3) * 2.0 / 255.0;
        assert!((tone - 1.0).abs() < 0.04, "layer {layer}: tone {tone}");
        assert!((hue - 1.0).abs() < 0.04, "layer {layer}: hue {hue}");
        let side = SIDE as usize;
        let at = |x: usize, y: usize| f64::from(full[(y * side + x) * 4 + 2]);
        let jump = |a: usize, b: usize| {
            (0..side).map(|y| (at(a, y) - at(b, y)).abs()).sum::<f64>() / side as f64
        };
        let inside = jump(300, 301).max(jump(511, 512));
        assert!(inside > 0.5, "layer {layer} has no detail");
        assert!(jump(side - 1, 0) < 1.6 * inside, "layer {layer} has a seam");
        let top = level(&gpu, &tiles.texture, layer, MIPS - 1);
        assert!(
            (f64::from(top[2]) - 85.0).abs() < 2.0,
            "layer {layer}: {top:?}"
        );
    }
}
