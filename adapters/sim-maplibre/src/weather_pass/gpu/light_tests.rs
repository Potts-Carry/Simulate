//! Render the production per-slot pipeline over known reversed-Z geometry.
//! A small off-axis crop has the same focal length as a 45° 720p/1080p view.

use std::error::Error;

use glam::{Mat4, Vec3};
use maplibre::render::host_gpu::HostGpu;
use sim_render::WeatherRenderFrame;

use super::{UploadQueue, ViewSlotId, WeatherPassGpu, WeatherSlotFrame};
use crate::weather_pass::{
    GpuRunwayLight, SlotUniformInputs, light_bounds, node::draw_lights, pack_weather_uniform,
};

mod depth;
mod indicators;

const WIDTH: u32 = 256;
const HEIGHT: u32 = 192;
const NEAR: f32 = 0.05;
const LAMP_DEPTH: f32 = 1500.0;
type TestResult<T = ()> = Result<T, Box<dyn Error>>;

struct View {
    lines: u32,
    grade: f32,
    night: f32,
    visibility_m: f32,
    pilot: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            lines: 720,
            grade: 0.0,
            night: 0.8,
            visibility_m: 40000.0,
            pilot: true,
        }
    }
}

impl View {
    fn focal(&self) -> f32 {
        self.lines as f32 * 0.5 / 22.5_f32.to_radians().tan()
    }

    fn frame(&self, lights: Vec<GpuRunwayLight>) -> WeatherSlotFrame {
        let fov = 2.0 * (HEIGHT as f32 * 0.5 / self.focal()).atan();
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(
            fov,
            WIDTH as f32 / HEIGHT as f32,
            NEAR,
        );
        let view = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::Y, Vec3::Z);
        let clip = proj * view;
        let viewport_px = [WIDTH as f32, HEIGHT as f32];
        let light_rect = light_bounds(&lights, clip, viewport_px);
        let mut weather = WeatherRenderFrame::CLEAR;
        weather.visibility_m = self.visibility_m;
        let input = SlotUniformInputs {
            camera_msl_m: 80.0,
            clip_from_enu: clip,
            inv_view_proj: clip.inverse(),
            enu_from_cam: view.inverse(),
            body_from_enu: Mat4::IDENTITY,
            sun_enu: [0.0, 0.0, 1.0],
            daylight: 1.0 - self.night,
            near_m: NEAR,
            night_factor: self.night,
            viewport_px,
            runway_axis: [0.0, 1.0, self.grade, f32::from(self.pilot)],
            light_rect,
        };
        WeatherSlotFrame {
            weather,
            uniform: pack_weather_uniform(&weather, &input),
            runway_light_instances: lights,
            light_rect,
        }
    }
}

struct Bench {
    queue: UploadQueue,
    device: wgpu::Device,
    gpu: WeatherPassGpu,
    color: wgpu::Texture,
    can_read: bool,
}

impl Bench {
    fn new(host: &HostGpu, format: wgpu::TextureFormat) -> Self {
        let device = host.device.clone();
        let queue = UploadQueue::new(host.queue.clone());
        let gpu = WeatherPassGpu::new(&device, &queue, format, wgpu::TextureFormat::Depth32Float);
        let color = texture(&device, format, 1, wgpu::TextureUsages::COPY_SRC);
        let can_read = host.adapter.get_info().backend != wgpu::Backend::Noop;
        Self {
            queue,
            device,
            gpu,
            color,
            can_read,
        }
    }

    fn render(
        &mut self,
        frame: &WeatherSlotFrame,
        depth: Option<&wgpu::Texture>,
    ) -> TestResult<Photo> {
        let id = ViewSlotId::from(0);
        self.gpu.upload_slot(
            &self.device,
            &self.queue,
            id,
            frame,
            depth,
            Some(&self.color),
        );
        let slot = self.gpu.slots.get(&id).ok_or("unprepared weather slot")?;
        let binding = depth.and_then(|d| self.gpu.draw_depth(&self.device, slot, d));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let view = self.color.create_view(&Default::default());
        self.clear(&mut encoder, &view);
        draw_lights(
            &mut encoder,
            &view,
            &self.gpu,
            slot,
            binding.as_deref(),
            &self.gpu.clear_transmittance,
        );
        self.queue.submit([encoder.finish()]);
        if !self.can_read || self.color.format() == wgpu::TextureFormat::Rgba16Float {
            return Ok(Photo(Vec::new()));
        }
        let rgba = crate::runtime::read_texture_rgba_blocking(
            &self.device,
            self.queue.inner(),
            &self.color,
        )?;
        Ok(Photo(rgba))
    }

    fn clear(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
        // Same stored grey (sRGB byte 51) on both types of display attachment.
        let v = if self.color.format().is_srgb() {
            0.033_104_766
        } else {
            0.2
        };
        let color = wgpu::Color {
            r: v,
            g: v,
            b: v,
            a: 0.4,
        };
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }
}

fn texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lamp readback test"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
        view_formats: &[],
    })
}

struct Photo(Vec<u8>);

impl Photo {
    fn pixel(&self, x: u32, y: u32) -> TestResult<[u8; 4]> {
        let offset = ((y * WIDTH + x) * 4) as usize;
        Ok(self
            .0
            .get(offset..offset + 4)
            .ok_or("missing RGBA")?
            .try_into()?)
    }
}

fn test_row(view: &View) -> WeatherSlotFrame {
    let mut lights = Vec::new();
    for column in 0..8 {
        let x = (column as f32 * 32.0 + 16.5 - WIDTH as f32 * 0.5) * LAMP_DEPTH / view.focal();
        let lamp = GpuRunwayLight {
            pos_radius: [x, LAMP_DEPTH, -LAMP_DEPTH * 3_f32.to_radians().tan(), 0.09],
            color_intensity: [1.0, 0.006, 0.004, if column == 5 { 0.0 } else { 1.75 }],
            spacing: [0.0; 4],
        };
        lights.push(lamp);
        if column == 7 {
            lights.push(GpuRunwayLight {
                color_intensity: [0.004, 1.0, 0.15, 1.75],
                ..lamp
            });
        }
    }
    view.frame(lights)
}

#[test]
fn a_cloud_bank_hides_only_the_lamps_behind_it() -> TestResult {
    let Some(host) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let mut bench = Bench::new(&host, wgpu::TextureFormat::Rgba8Unorm);
    let frame = test_row(&View::default());
    let clear = bench.render(&frame, None)?;
    // The lamps occupy a cropped target centred near row 141. The cloud
    // history covers the full screen, with only its lower left opaque.
    let bank = texture(
        &bench.device,
        wgpu::TextureFormat::Rgba8Unorm,
        1,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let mut rgba = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let clear_air = x >= WIDTH / 2 || y < HEIGHT / 2;
            rgba.extend_from_slice(&[0, 0, 0, if clear_air { 255 } else { 0 }]);
        }
    }
    bench.queue.inner().write_texture(
        bank.as_image_copy(),
        &rgba,
        wgpu::TexelCopyBufferLayout {
            bytes_per_row: Some(WIDTH * 4),
            ..Default::default()
        },
        bank.size(),
    );
    bench.gpu.clear_transmittance = bench
        .gpu
        .bind_transmittance(&bench.device, &bank.create_view(&Default::default()));
    let cloudy = bench.render(&frame, None)?;
    if bench.can_read {
        let [bright, ..] = clear.pixel(16, 141)?;
        assert!(bright > 180);
        assert_eq!(cloudy.pixel(16, 141)?, [51, 51, 51, 102]);
        assert_eq!(cloudy.pixel(240, 141)?, clear.pixel(240, 141)?);
    }
    Ok(())
}

#[test]
fn run_all_lamp_pipelines_and_compare_display_encodings() -> TestResult {
    let host = crate::tests::gpu::validation_gpu()?;
    let view = View::default();
    let frame = test_row(&view);
    let mut reference = None::<Photo>;
    for format in [
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureFormat::Rgba16Float,
    ] {
        let mut bench = Bench::new(&host, format);
        let direct = bench.render(&frame, None)?;
        for samples in [1, 4] {
            let depth = depth::render(&bench, &view, samples);
            let result = bench.render(&frame, Some(&depth))?;
            if bench.can_read && format != wgpu::TextureFormat::Rgba16Float {
                depth::check_pixels(&direct, &result)?;
            }
        }
        if bench.can_read {
            match format {
                wgpu::TextureFormat::Rgba16Float => check_hdr_peak(&bench)?,
                wgpu::TextureFormat::Rgba8Unorm => check_weather_and_aperture(&mut bench, &direct)?,
                _ => {}
            }
        }
        if bench.can_read
            && let Some(other) = &reference
            && format.is_srgb()
        {
            assert_eq!(other.0.len(), direct.0.len());
            assert!(
                other
                    .0
                    .iter()
                    .zip(&direct.0)
                    .all(|(a, b)| a.abs_diff(*b) <= 2)
            );
        }
        reference = Some(direct);
    }
    Ok(())
}

#[test]
fn sloped_flush_lamps_keep_the_lower_halo() -> TestResult {
    let Some(host) = crate::tests::gpu::try_host_gpu() else {
        return Ok(());
    };
    let mut bench = Bench::new(&host, wgpu::TextureFormat::Rgba8Unorm);
    for grade in [-0.02, 0.02] {
        let view = View {
            grade,
            ..View::default()
        };
        let frame = test_row(&view);
        let direct = bench.render(&frame, None)?;
        let depth = depth::render(&bench, &view, 1);
        depth::check_pixels(&direct, &bench.render(&frame, Some(&depth))?)?;
    }
    let mut cabin = test_row(&View::default());
    cabin.weather.is_cockpit_view = true;
    let depth = depth::render(&bench, &View::default(), 1);
    let photo = bench.render(&cabin, Some(&depth))?;
    assert_ne!(photo.pixel(16, 141)?, photo.pixel(0, 0)?);
    let next = depth::render(&bench, &View::default(), 1);
    let slot = bench.gpu.slots.get(&ViewSlotId::from(0)).ok_or("no slot")?;
    let actual = bench
        .gpu
        .draw_depth(&bench.device, slot, &next)
        .ok_or("no binding after resize")?;
    assert_eq!(actual.texture, next);
    drop(actual);
    let protected = bench.render(&cabin, None)?;
    assert_eq!(protected.pixel(16, 141)?, protected.pixel(0, 0)?);
    Ok(())
}

/// Read one pixel containing both a green and a red lamp. Positive half
/// floats sort by their bits. Both channels must exceed display white.
fn check_hdr_peak(bench: &Bench) -> TestResult {
    let staging = bench.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("HDR lamp readback"),
        size: 8,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = bench.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d {
                x: 240,
                y: 141,
                z: 0,
            },
            ..bench.color.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: Default::default(),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    bench.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging.map_async(wgpu::MapMode::Read, .., move |result| {
        tx.send(result).ok();
    });
    bench.device.poll(wgpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let bytes: [u8; 8] = staging.get_mapped_range(..)?.as_ref().try_into()?;
    let [r0, r1, g0, g1, b0, b1, a0, a1] = bytes;
    let [r, g, b, a] = [[r0, r1], [g0, g1], [b0, b1], [a0, a1]].map(u16::from_ne_bytes);
    assert!((0x3c01..0x4200).contains(&r) && (0x3c01..0x4200).contains(&g));
    assert!(b < 0x3c00);
    assert_eq!(a, 0x3666); // 0.4 in binary16, unchanged by the light pass.
    Ok(())
}

fn check_weather_and_aperture(bench: &mut Bench, clear: &Photo) -> TestResult {
    let mist = View {
        visibility_m: 2500.0,
        ..View::default()
    };
    let result = bench.render(&test_row(&mist), None)?;
    let [core, ..] = result.pixel(16, 141)?;
    let [wing, ..] = result.pixel(20, 141)?;
    let [clear_core, ..] = clear.pixel(16, 141)?;
    let [clear_wing, ..] = clear.pixel(20, 141)?;
    assert!(core < clear_core && wing > clear_wing + 3);
    let view = View::default();
    let diameter = |radius| GpuRunwayLight {
        pos_radius: [0.0, 25.0, 0.0, radius],
        color_intensity: [1.0, 0.94, 0.82, 1.5],
        spacing: [0.0; 4],
    };
    // At 25 m, four pixels are inside a 35 cm strobe but outside an 18 cm inset.
    let wide = bench.render(&view.frame(vec![diameter(0.175)]), None)?;
    let narrow = bench.render(&view.frame(vec![diameter(0.09)]), None)?;
    let [inside, ..] = wide.pixel(132, 96)?;
    let [outside, ..] = narrow.pixel(132, 96)?;
    assert!(inside > 190 && outside < 110);
    Ok(())
}
