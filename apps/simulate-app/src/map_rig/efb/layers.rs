//! EFB layer controls and the corresponding tablet toolbar state.

use super::{EfbRig, EfbStatus};
use crate::error::AppSimError;
use sim_maplibre::{EfbBasemap, EfbDisplayMode, EfbFollowMode, EfbLayerFlags};

impl EfbRig {
    /// What the EFB shows.
    #[must_use]
    pub fn status(&self) -> EfbStatus {
        let follow = self.surface.follow_mode();
        EfbStatus {
            mode: self.mode(),
            collapsed: self.collapsed && self.mode() == EfbDisplayMode::CompactCorner,
            zoom: self.surface.zoom(),
            north_up: follow == EfbFollowMode::FollowNorthUp,
            custom_bearing: self.surface.has_custom_bearing(),
            free_pan: follow == EfbFollowMode::FreePan,
            plate_shown: self.plate_visible(),
            plate_opacity_pct: (self.surface.plate_opacity() * 100.0).round() as u32,
            diagram_shown: self.diagram_shown,
            graphic_tfr: self.graphics.as_ref().map(|feed| feed.status()),
            airport: self
                .airport
                .as_ref()
                .map_or_else(String::new, |a| a.0.clone()),
            plate_title: self.plate_title.clone(),
            satellite: self.surface.basemap() == EfbBasemap::Satellite,
        }
    }

    pub(super) fn mode_index(&self) -> usize {
        match self.mode() {
            EfbDisplayMode::CompactCorner => 0,
            EfbDisplayMode::ExpandedEfb => 1,
        }
    }

    fn plate_visible(&self) -> bool {
        self.surface.approach_plate().is_some()
            && self.plate_shown.get(self.mode_index()).copied() == Some(true)
    }

    pub(super) fn apply_layers(&mut self) -> Result<(), AppSimError> {
        let layers = EfbLayerFlags {
            approach_plate: self.plate_shown.get(self.mode_index()).copied() == Some(true),
            airport_diagram: self.diagram_shown,
            ..EfbLayerFlags::default()
        };
        if layers != self.surface.layers() {
            self.surface.set_layers(layers)?;
        }
        Ok(())
    }
}
