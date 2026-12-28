//! Which airframe and per-tail livery the truth scene draws for ownship.

use std::sync::Arc;

use super::TruthSceneMap;
use crate::usd_aircraft::Card;
use crate::{MapAdapterError, OwnshipVisualKind, TrafficModelId, UsdAircraftAsset};

impl TruthSceneMap {
    /// Selects the 3D airframe drawn for ownship; traffic keeps the scene's asset.
    ///
    /// A procedural airframe is built and uploaded the first time it is selected and kept
    /// for later switches. Fails, keeping the previous airframe, when the airframe cannot be
    /// built.
    pub fn set_ownship_visual(&mut self, kind: OwnshipVisualKind) -> Result<(), MapAdapterError> {
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        library.select_ownship(kind)
    }

    /// Installs an explicit per-tail [`UsdAircraftAsset`] (such as `N642SP`, `N53295`, or a
    /// runtime-imported external livery/variant) for ownship while traffic keeps the generic
    /// scene airframe.
    pub fn set_ownship_livery_asset(
        &mut self,
        asset: Arc<UsdAircraftAsset>,
    ) -> Result<(), MapAdapterError> {
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        library.set_custom_ownship(asset);
        Ok(())
    }

    /// Redraws the instrument face `name` on ownship from `first_row` down,
    /// wherever the airframe carries it. `rgba` holds whole
    /// [`crate::LIVE_FACE_BAND_PX`] bands of a [`crate::LIVE_FACE_PX`] wide
    /// sRGB picture. The face becomes a lit screen that gives off the picture's
    /// colours; alpha goes unused.
    ///
    /// The picture stays when ownship changes. It shows from the next drawn
    /// scene, not from [`Self::refresh_dials`].
    pub fn redraw_ownship_face(
        &mut self,
        name: &str,
        first_row: u32,
        rgba: &[u8],
    ) -> Result<(), MapAdapterError> {
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        library.redraw_live_face(name, first_row, rgba)
    }

    /// Redraws ownship's screen `name` with an sRGB picture of `size` pixels, the size that
    /// [`UsdAircraftAsset::live_screens`] gives for it. Only bands that changed are uploaded.
    /// Fails when ownship has no such screen, or has it at another size.
    pub fn redraw_ownship_screen(
        &mut self,
        name: &str,
        size: [u32; 2],
        rgba: &[u8],
    ) -> Result<(), MapAdapterError> {
        self.check_ownship_screen(name, size)?;
        for ([column, row], face) in crate::usd_aircraft::faces_of(size, rgba)? {
            self.redraw_ownship_face(&format!("{name}_{column}_{row}"), 0, &face)?;
        }
        Ok(())
    }

    /// Has ownship's screen `name` show `texture` as it is when the scene is next drawn. The
    /// texture has the size of the screen and is one flat picture in `Rgba8` or `Bgra8`,
    /// `Unorm` or `UnormSrgb`. Its bytes are sRGB in any of them, and what a shader or a
    /// render pass of its owner made of them is not looked into. It was made on the device of
    /// this scene with the usage `TEXTURE_BINDING`.
    ///
    /// Nothing is copied to memory or uploaded. The scene keeps the texture and may draw from
    /// it again, for an airframe that comes back, until the screen is redrawn.
    ///
    /// Fails when ownship has no such screen, or has it at another size, and when the texture
    /// cannot be drawn from. The screen is left as it was then. A texture of another
    /// `wgpu::Instance` cannot be told from one of this scene, and must not be given.
    pub fn show_on_ownship_screen(
        &mut self,
        name: &str,
        texture: &wgpu::Texture,
    ) -> Result<(), MapAdapterError> {
        let size = [texture.width(), texture.height()];
        self.check_ownship_screen(name, size)?;
        if let Some(detail) = crate::usd_pass::unfit(&self.runtime.host_gpu().device, texture) {
            return Err(MapAdapterError::LiveScreenTexture {
                name: name.to_owned(),
                detail,
            });
        }
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        for tile in crate::usd_aircraft::tiles_of(size) {
            let card = Card {
                texture: texture.clone(),
                tile,
            };
            library.show_live_card(format!("{name}_{}_{}", tile[0], tile[1]), card);
        }
        Ok(())
    }

    fn check_ownship_screen(
        &self,
        name: &str,
        [width, height]: [u32; 2],
    ) -> Result<(), MapAdapterError> {
        let asset = self.active_ownship_asset();
        let mut screens = asset.iter().flat_map(|asset| asset.live_screens());
        if screens.any(|screen| screen == (name, [width, height])) {
            return Ok(());
        }
        Err(MapAdapterError::NoSuchLiveScreen {
            name: name.to_owned(),
            width,
            height,
        })
    }

    /// Registers a non-ownship OpenUSD airframe for traffic or ground NPCs, returning its handle.
    pub fn register_traffic_model(
        &mut self,
        asset: Arc<UsdAircraftAsset>,
    ) -> Result<TrafficModelId, MapAdapterError> {
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        Ok(library.register_traffic_model(asset))
    }

    /// Active ownship [`UsdAircraftAsset`] currently rendered in external and cabin views.
    #[must_use]
    pub fn active_ownship_asset(&self) -> Option<Arc<UsdAircraftAsset>> {
        self.aircraft_library
            .try_borrow()
            .ok()
            .and_then(|library| library.active_ownship_asset())
    }

    /// The 3D airframe drawn for ownship.
    #[must_use]
    pub fn ownship_visual(&self) -> OwnshipVisualKind {
        self.aircraft_library
            .try_borrow()
            .map_or(OwnshipVisualKind::default(), |library| {
                library.ownship_kind()
            })
    }

    /// Sets whether ownship 3D cockpit controls (yoke/stick/column) are hidden in interior views.
    pub fn set_hide_cockpit_controls(&mut self, hide: bool) {
        self.hide_cockpit_controls = hide;
    }

    /// Whether ownship 3D cockpit controls (yoke/stick/column) are hidden in interior views.
    #[must_use]
    pub const fn hides_cockpit_controls(&self) -> bool {
        self.hide_cockpit_controls
    }

    /// Sets the exposure time of the camera the scene is drawn for, which a turning
    /// propeller smears over; the eye's by default.
    pub fn set_shutter_exposure_s(&mut self, shutter_s: f64) {
        self.shutter_s = shutter_s;
    }

    /// Updates per-prim ownship cockpit-control delta transforms (in USD airframe rest
    /// coordinates) on the existing draw path without rebuilding meshes.
    pub fn set_ownship_cockpit_poses(
        &mut self,
        prim_paths: &[String],
        transforms: &[glam::DMat4],
    ) -> Result<(), MapAdapterError> {
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        library.set_ownship_cockpit_poses(prim_paths, transforms);
        Ok(())
    }

    /// Clears all ownship cockpit-control delta transform overrides.
    pub fn clear_ownship_cockpit_poses(&mut self) -> Result<(), MapAdapterError> {
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        library.clear_ownship_cockpit_poses();
        Ok(())
    }

    /// Lights the lamps on ownship's panel ([`PartRole::PanelLamp`](crate::PartRole)) at
    /// `prim_paths`, each by its share in `light` of what its material gives off, in linear
    /// red, green and blue. All others are dark.
    ///
    /// # Errors
    ///
    /// Returns [`MapAdapterError`] while a frame uses the airframes.
    pub fn light_ownship_lamps(
        &mut self,
        prim_paths: &[String],
        light: &[[f32; 3]],
    ) -> Result<(), MapAdapterError> {
        let mut library =
            self.aircraft_library
                .try_borrow_mut()
                .map_err(|_| MapAdapterError::OpenUsd {
                    detail: "ownship airframe library is in use by a frame".to_owned(),
                })?;
        library.light_ownship_lamps(prim_paths, light);
        Ok(())
    }
}
