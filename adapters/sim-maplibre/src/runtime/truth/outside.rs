//! The sensor slot as the operator's own outside view.
//!
//! The slot normally holds a bare optical picture at the sensor's size, stepped on the
//! sensor's exposures. While the operator looks through a camera that watches the
//! aircraft from outside, it is a window on the world instead: the window's size, with
//! sky, clouds, weather, foliage and water. It stays isolated from the OTW slot, so
//! display-only Google 3D Tiles are never drawn in it.

use maplibre::headless::ViewSlotId;

use super::super::validate_size;
use super::{TruthSceneMap, views::OtwSlotRecords};
use crate::{
    AtmosphereQuality, ConformalFrameStamp, MapAdapterError,
    usd_pass::sun_in_anchor_enu,
    water::{SlotWaterFrame, moon_in_anchor_enu},
};

/// Rows an outside view is taller than the window, to fall off its lower edge.
///
/// The renderer renews a slot's multisample target only when the size it draws differs
/// from the size drawn last, by any slot. A sensor slot resized to exactly the window's
/// size right after the window drew would keep its old target and fail validation.
const SPARE_ROWS: u32 = 1;

/// The sensor slot's two uses and what they need.
#[derive(Clone, Copy, Debug)]
pub(super) struct OutsideView {
    /// Pixels of the optical sensor, restored when the operator looks elsewhere.
    optical_size: [u32; 2],
    shown: bool,
}

impl OutsideView {
    pub(super) const fn hidden(optical_size: [u32; 2]) -> Self {
        Self {
            optical_size,
            shown: false,
        }
    }
}

impl TruthSceneMap {
    /// Makes the sensor slot the operator's outside view at the window's `size`, or the
    /// optical sensor again when `None`.
    pub fn set_outside_view(&mut self, size: Option<[u32; 2]>) -> Result<(), MapAdapterError> {
        let shown = size.is_some();
        let [width, height] = size.map_or(self.outside_view.optical_size, |[w, h]| {
            [w, h.saturating_add(SPARE_ROWS)]
        });
        if self.sensor_size != [width, height] {
            let phys = validate_size(width, height)?;
            self.map
                .resize_view_slot(self.sensor_slot, phys)
                .map_err(|source| MapAdapterError::MultiView { source })?;
            self.sensor_size = [width, height];
            self.last_sensor_stamp = None;
            self.prev_slot_stamps.remove(&self.sensor_slot);
        }
        if self.outside_view.shown != shown {
            self.outside_view.shown = shown;
            // The sensor is served last with ground textures. The operator's eye goes first.
            self.map
                .set_view_slot_drape_priority(self.sensor_slot, i32::from(shown))
                .map_err(|source| MapAdapterError::MultiView { source })?;
            self.prev_slot_stamps.remove(&self.sensor_slot);
        }
        Ok(())
    }

    /// Height of the outside view in the sensor slot over the height of the window it fills,
    /// or `None` while the slot is the optical sensor.
    #[must_use]
    pub fn outside_view_height_norm(&self) -> Option<f32> {
        let [_, height] = self.sensor_size;
        let window = height.saturating_sub(SPARE_ROWS).max(1);
        self.outside_view
            .shown
            .then_some(height as f32 / window as f32)
    }

    /// Whether `slot` is a bare optical picture, without sky, clouds or water.
    pub(super) fn is_optical(&self, slot: ViewSlotId) -> bool {
        slot == self.sensor_slot && !self.outside_view.shown
    }

    /// Records the water and foliage of an outside view, but no Google 3D Tiles.
    pub(super) fn record_outside_scenery(
        &self,
        records: &mut OtwSlotRecords,
        slot: ViewSlotId,
        stamp: ConformalFrameStamp,
        airframe: Option<glam::Vec4>,
    ) {
        if slot != self.sensor_slot || self.is_optical(slot) {
            return;
        }
        let (sun_enu, daylight) = sun_in_anchor_enu(&stamp, self.sun_ecef);
        let water = SlotWaterFrame {
            stamp,
            airframe: airframe
                .filter(|_| self.atmosphere_weather.quality == AtmosphereQuality::High),
            sun_enu,
            moon_enu: moon_in_anchor_enu(&stamp, self.moon_ecef),
            daylight,
            sun_visible_fraction: self.sun_visible_fraction,
            elapsed_s: records.elapsed_s,
            weather: self.water_weather,
            google_active: false,
        };
        records.primary_water.get_or_insert(water);
        records.water_slots.insert(slot, water);
    }
}
