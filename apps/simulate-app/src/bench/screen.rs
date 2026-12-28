//! The cockpit of the bench, drawn for pictures.

#[cfg(test)]
mod turn;

use std::path::Path;

use sim_cockpit_3d::PoseBuffer;
use sim_maplibre::HostGpu;
use sim_render::{CompositorPass, CompositorTarget, HeadlessGpu, VectorScenePass};

use crate::camera_view::LookOffset;
use crate::cockpit_rig::CockpitRig;
use crate::error::AppSimError;
use crate::flight::Flight;
use crate::gallery::{
    create_target_texture, ensure_capture_allowed, readback_target_rgba, save_png,
};
use crate::map_rig::ScenerySource;
use crate::sky_rig::SkyFrame;
use crate::world_surface::WorldSurfaceHandle;

/// Tiles come over the network between two frames.
const BETWEEN_FRAMES: std::time::Duration = std::time::Duration::from_millis(30);

pub(crate) struct Screen {
    pub(super) size_px: [u32; 2],
    pub(crate) gpu: HeadlessGpu,
    compositor: CompositorPass,
    target: wgpu::Texture,
    pub(crate) rig: CockpitRig,
    /// Counts the frames whose controls were handed to the rig.
    poses_revision: u64,
    /// The last field: the next cockpit waits until the device of this one is gone.
    #[cfg(test)]
    _turn: turn::Turn<'static>,
}

impl Screen {
    /// A cockpit of `size_px` and the ground it is to fly over.
    pub(super) fn new(
        scenery: ScenerySource,
        size_px: [u32; 2],
    ) -> Result<Option<(Self, WorldSurfaceHandle)>, AppSimError> {
        #[cfg(test)]
        let turn = turn::COCKPITS.take_blocking();
        let Ok(gpu) = pollster::block_on(HeadlessGpu::new()) else {
            return Ok(None);
        };
        if gpu.backend == wgpu::Backend::Gl {
            return Ok(None);
        }
        let host_gpu = HostGpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        };
        let hud_pass = pollster::block_on(VectorScenePass::new(&gpu.device))?;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let compositor = pollster::block_on(CompositorPass::new(&gpu.device, format))?;
        let surface = WorldSurfaceHandle::new();
        let rig =
            CockpitRig::new_with_gpu(host_gpu, size_px, Some(scenery), hud_pass, surface.clone())?;
        let screen = Self {
            size_px,
            compositor,
            target: create_target_texture(&gpu.device, size_px),
            rig,
            gpu,
            poses_revision: 0,
            #[cfg(test)]
            _turn: turn,
        };
        Ok(Some((screen, surface)))
    }

    /// Draws one frame of `flight` for a head turned by `look`.
    pub(super) fn draw_blocking(
        &mut self,
        flight: &Flight,
        look: LookOffset,
    ) -> Result<(), AppSimError> {
        self.show_controls(flight);
        let mode = self.rig.supervisor().viewport_mode();
        let ahead = flight.display_camera(mode)?;
        let shown = flight.display_vehicle_state();
        let camera = look.apply_on(flight.world().body(), mode, ahead, &shown);
        let sky = SkyFrame::of_world(flight.world());
        let queue = &self.gpu.queue;
        let _globe = self
            .rig
            .prepare_frame(queue, self.size_px, flight, &camera, &sky, &[])?;
        self.wait_blocking()?;
        std::thread::sleep(BETWEEN_FRAMES);
        Ok(())
    }

    /// Has the cockpit show its controls where they stand in `flight`.
    fn show_controls(&mut self, flight: &Flight) {
        let (Some(scene), Some((_, positions))) =
            (flight.cockpit_3d_scene(), flight.cockpit_3d_state())
        else {
            self.rig.clear_cockpit_3d_poses();
            return;
        };
        let mut poses = PoseBuffer::default();
        let hidden = self.rig.hides_cockpit_controls();
        flight.pose_cockpit(&positions, hidden, &mut poses);
        self.poses_revision = self.poses_revision.wrapping_add(1);
        let (paths, moved) = (scene.prim_paths(), poses.prim_transforms());
        self.rig
            .set_cockpit_3d_poses(paths, moved, self.poses_revision);
    }

    /// Saves the last frame drawn in `file`.
    pub(super) fn save_blocking(&self, flight: &Flight, file: &Path) -> Result<(), AppSimError> {
        ensure_capture_allowed(&self.rig)?;
        let gpu = &self.gpu;
        let view = self.target.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.compositor.encode(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            CompositorTarget {
                view: &view,
                clear: Some(wgpu::Color::BLACK),
                size_px: self.size_px,
            },
            &self.rig.overlay_quads(flight.world()),
        );
        gpu.queue.submit([encoder.finish()]);
        self.wait_blocking()?;
        let rgba = readback_target_rgba(&gpu.device, &gpu.queue, &self.target)?;
        save_png(file, self.size_px, rgba)?;
        gpu.check_device()?;
        Ok(())
    }

    fn wait_blocking(&self) -> Result<(), AppSimError> {
        let waited = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        waited.map(|_| ()).map_err(|err| AppSimError::Screenshot {
            detail: err.to_string(),
        })
    }
}
