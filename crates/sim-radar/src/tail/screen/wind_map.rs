//! The wind behind the aircraft, from above.

use glam::DVec2;

use super::TailView;
use crate::tail::wind::{LAYER_M, SQUARE_M};
use crate::tail::{TailControls, TailRadar};

/// Side of the map's cells, km: half of a measured square, which may lie
/// askew to the map.
const CELL_KM: f64 = SQUARE_M * 0.5e-3;
/// How far behind the aircraft the map reaches, in shown ranges.
const DEPTH: f64 = 1.0;
/// Mean radius of the Earth, km.
const EARTH_KM: f64 = 6_371.0;

/// Wind in one cell and how far from its middle it was measured, km.
#[derive(Debug, Clone, Copy)]
struct Cell {
    /// To the right and backward, m/s.
    wind: DVec2,
    off_km: f64,
}

/// The winds of one layer, laid out with the aircraft's nose up.
#[derive(Debug, Clone, Default)]
pub(super) struct WindMap {
    range_km: f64,
    columns: usize,
    cells: Vec<Option<Cell>>,
}

impl WindMap {
    pub(super) fn gather(&mut self, radar: &TailRadar, view: &TailView, controls: &TailControls) {
        self.range_km = controls.range_km;
        self.columns = (2.0 * self.range_km / CELL_KM).ceil() as usize;
        let rows = (DEPTH * self.range_km / CELL_KM).ceil() as usize;
        self.cells.clear();
        self.cells.resize(self.columns * rows, None);
        let layer = (controls.wind_height_km * 1.0e3 / LAYER_M).floor();
        let (sin, cos) = view.heading_deg.to_radians().sin_cos();
        // North and east to right and backward.
        let turned = |north: f64, east: f64| {
            DVec2::new(east * cos - north * sin, -(north * cos + east * sin))
        };
        let here = view.position;
        let shrink = here.lat_rad.cos();
        for wind in radar.winds().flat_map(|sheet| &sheet.winds) {
            if (wind.position.height_m / LAYER_M).floor() != layer {
                continue;
            }
            let north_km = (wind.position.lat_rad - here.lat_rad) * EARTH_KM;
            let east_km = (wind.position.lon_rad - here.lon_rad) * EARTH_KM * shrink;
            let at = turned(north_km, east_km);
            if at.x.abs() < self.range_km + 2.0 * CELL_KM {
                self.lay(at, turned(wind.north_m_s, wind.east_m_s));
            }
        }
    }

    /// Lays a wind measured at `at` over the cells of its square. Of two winds
    /// the one measured closer to a cell stands, and of two as close the later.
    fn lay(&mut self, at: DVec2, wind: DVec2) {
        let first = |v: f64| (v / CELL_KM - 1.5).ceil();
        let (left, front) = (first(at.x + self.range_km), first(at.y));
        for step in 0..9_u32 {
            let column = left + f64::from(step % 3);
            let row = front + f64::from(step / 3);
            if column < 0.0 || row < 0.0 || column as usize >= self.columns {
                continue;
            }
            let middle = DVec2::new(
                (column + 0.5) * CELL_KM - self.range_km,
                (row + 0.5) * CELL_KM,
            );
            let off_km = middle.distance(at);
            let slot = self
                .cells
                .get_mut(row as usize * self.columns + column as usize);
            if let Some(slot) =
                slot.filter(|slot| slot.is_none_or(|kept: Cell| off_km <= kept.off_km))
            {
                *slot = Some(Cell { wind, off_km });
            }
        }
    }

    /// Wind to the right and backward at a place given in shown ranges.
    pub(super) fn at(&self, across: f64, behind: f64) -> Option<DVec2> {
        let column = (across + 1.0) * self.range_km / CELL_KM;
        let row = behind * self.range_km / CELL_KM;
        if column < 0.0 || row < 0.0 || column as usize >= self.columns {
            return None;
        }
        let cell = self
            .cells
            .get(row as usize * self.columns + column as usize)?;
        cell.map(|cell| cell.wind)
    }
}
