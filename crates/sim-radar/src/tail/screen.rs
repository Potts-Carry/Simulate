//! The tail radar's console: two slices across the flight path and a map of
//! the wind behind the aircraft.

use std::ops::Range;

use glam::DVec2;
use sim_geo::Geodetic;

use super::{TailControls, TailRadar};
use crate::RadarError;
use crate::lettering::{Anchor, Pen, blend};
use crate::ppi::SIDE_PX;

mod colours;
mod section;
#[cfg(test)]
mod tests;
mod wind_map;

use colours::{BACKGROUND, INK, SCREEN_EDGE, SWEEP, echo_colour, speed_colour, wind_colour};
use section::Section;
use wind_map::WindMap;

/// Height the slices reach up to, km.
const TOP_KM: f64 = 15.0;
/// Air under the sea's surface is shown nowhere; the slices start at it.
const HEIGHT_MARKS_KM: [f64; 4] = [0.0, 5.0, 10.0, 15.0];
/// Distance between wind arrows, as a share of the shown range.
const ARROW_STEP: f64 = 0.2;
/// Length of the arrow of a [`FULL_ARROW_M_S`] wind, in halves of the picture.
const ARROW_LENGTH: f64 = 0.15;
const FULL_ARROW_M_S: f64 = 60.0;

/// A box on the picture, in halves of its side from its middle, `y` down.
#[derive(Debug, Clone, Copy)]
struct Panel {
    top: f64,
    bottom: f64,
}

const LEFT: f64 = -0.80;
const RIGHT: f64 = 0.74;
const ECHO: Panel = Panel {
    top: -0.82,
    bottom: -0.42,
};
const SPEED: Panel = Panel {
    top: -0.34,
    bottom: 0.06,
};
const WIND: Panel = Panel {
    top: 0.16,
    bottom: 0.86,
};
/// Columns the colour keys stand in.
const KEY: (f64, f64) = (0.78, 0.83);

impl Panel {
    /// How far `y` lies up this panel, zero to one.
    fn up(self, y: f64) -> Option<f64> {
        let up = (self.bottom - y) / (self.bottom - self.top);
        (0.0..1.0).contains(&up).then_some(up)
    }
}

/// What one pixel shows. Distances across are shares of the shown range.
#[derive(Debug, Clone, Copy)]
enum Place {
    Edge,
    Echo { across: f32, height_km: f32 },
    Speed { across: f32, height_km: f32 },
    Wind { across: f32, behind: f32 },
    Key([u8; 3]),
}

impl Place {
    fn at(x: f64, y: f64) -> Self {
        let across = (2.0 * (x - LEFT) / (RIGHT - LEFT) - 1.0) as f32;
        let inside = (LEFT..RIGHT).contains(&x);
        let key = (KEY.0..KEY.1).contains(&x);
        if let Some(up) = ECHO.up(y) {
            let height_km = (up * TOP_KM) as f32;
            if inside {
                return Self::Echo { across, height_km };
            }
            if key {
                return Self::Key(colours::echo_key(up));
            }
        }
        if let Some(up) = SPEED.up(y) {
            let height_km = (up * TOP_KM) as f32;
            if inside {
                return Self::Speed { across, height_km };
            }
            if key {
                return Self::Key(colours::speed_key(up));
            }
        }
        if let Some(up) = WIND.up(y) {
            if inside {
                let behind = ((y - WIND.top) / (0.5 * (RIGHT - LEFT))) as f32;
                return Self::Wind { across, behind };
            }
            if key {
                return Self::Key(colours::wind_key(up));
            }
        }
        Self::Edge
    }
}

/// Where the aircraft is as the console is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailView {
    /// Position of the aircraft.
    pub position: Geodetic,
    /// Where its nose points, clockwise from true north, degrees.
    pub heading_deg: f64,
}

/// Draws a [`TailRadar`] as a square sRGB picture and keeps the work that does
/// not change between frames.
#[derive(Debug, Clone)]
pub struct TailScreen {
    size_px: u32,
    places: Vec<Place>,
    /// Frames and lettering for the settings they were drawn for.
    frame: Vec<u8>,
    framed_for: Option<TailControls>,
    /// What one picture is drawn from, gathered as its first row is.
    section: Section,
    winds: WindMap,
    ink: Vec<u8>,
    rgba8: Vec<u8>,
}

impl TailScreen {
    /// A blank console with a picture `size_px` on a side.
    pub fn new(size_px: u32) -> Result<Self, RadarError> {
        let (min_px, max_px) = SIDE_PX;
        if !(min_px..=max_px).contains(&size_px) {
            return Err(RadarError::InvalidScreen {
                size_px,
                min_px,
                max_px,
            });
        }
        let middle = |n: u32| (f64::from(n) + 0.5) / (0.5 * f64::from(size_px)) - 1.0;
        let places: Vec<Place> = (0..size_px)
            .flat_map(|row| (0..size_px).map(move |column| (column, row)))
            .map(|(column, row)| Place::at(middle(column), middle(row)))
            .collect();
        let pixels = places.len();
        Ok(Self {
            size_px,
            places,
            frame: Vec::new(),
            framed_for: None,
            section: Section::default(),
            winds: WindMap::default(),
            ink: vec![0; pixels],
            rgba8: vec![255; pixels * 4],
        })
    }

    /// Side of the picture, pixels.
    #[must_use]
    pub const fn size_px(&self) -> u32 {
        self.size_px
    }

    /// Draws `radar` and returns its rows from the top, RGBA8, opaque.
    pub fn draw(&mut self, radar: &TailRadar, view: &TailView) -> &[u8] {
        self.draw_rows(radar, view, 0..self.size_px)
    }

    /// Draws and returns only `rows` of the picture, counted from the top, so
    /// a host can spread one picture over several frames. Every row shows the
    /// radar as it stood when the first one was drawn. Rows below the picture
    /// are left out.
    pub fn draw_rows(&mut self, radar: &TailRadar, view: &TailView, rows: Range<u32>) -> &[u8] {
        if rows.start == 0 || self.framed_for != Some(radar.controls()) {
            self.gather(radar, view);
        }
        let side = self.size_px;
        let end = rows.end.min(side);
        let start = rows.start.min(end);
        let span = (start * side) as usize..(end * side) as usize;
        let places = self.places.get(span.clone()).unwrap_or_default();
        let ink = self.ink.get(span.clone()).unwrap_or_default();
        let bytes = span.start * 4..span.end * 4;
        let rgba = self.rgba8.get_mut(bytes).unwrap_or_default();
        let (section, winds) = (&self.section, &self.winds);
        for ((pixel, place), ink) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(places).zip(ink) {
            let [r, g, b] = blend(colour(section, winds, *place), INK, *ink);
            *pixel = [r, g, b, 255];
        }
        rgba
    }

    /// Takes in what `radar` shows now.
    fn gather(&mut self, radar: &TailRadar, view: &TailView) {
        let controls = radar.controls();
        if self.framed_for != Some(controls) {
            self.frame = frame(self.size_px, &controls);
            self.framed_for = Some(controls);
        }
        self.section.gather(radar, view, controls.range_km);
        self.winds.gather(radar, view, &controls);
        self.ink.clone_from(&self.frame);
        let mut pen = Pen::over(self.size_px, core::mem::take(&mut self.ink));
        let aloft = (view.position.height_m * 1.0e-3 / TOP_KM).clamp(0.0, 1.0);
        for panel in [ECHO, SPEED] {
            let y = panel.bottom + (panel.top - panel.bottom) * aloft;
            let x = 0.5 * (LEFT + RIGHT);
            pen.line([x - 0.02, y], [x + 0.02, y], 0.006, 1.0);
            pen.line([x, y - 0.02], [x, y + 0.02], 0.006, 1.0);
        }
        self.arrows(&mut pen);
        self.ink = pen.into_cover();
    }

    /// Inks an arrow down the wind at even steps over the map.
    fn arrows(&self, pen: &mut Pen) {
        let scale = 0.5 * (RIGHT - LEFT);
        let deep = (WIND.bottom - WIND.top) / scale;
        let columns = (1.0 / ARROW_STEP) as i32;
        let rows = (deep / ARROW_STEP) as i32;
        for row in 0..rows {
            for column in 1 - columns..columns {
                let across = f64::from(column) * ARROW_STEP;
                let behind = (f64::from(row) + 0.5) * ARROW_STEP;
                let Some(wind) = self.winds.at(across, behind) else {
                    continue;
                };
                let middle = DVec2::new(
                    0.5 * (LEFT + RIGHT) + across * scale,
                    WIND.top + behind * scale,
                );
                arrow(pen, middle, wind * (ARROW_LENGTH / FULL_ARROW_M_S));
            }
        }
    }
}

/// Inks an arrow of `length` about `middle`, both on the picture.
fn arrow(pen: &mut Pen, middle: DVec2, length: DVec2) {
    let (tail, tip) = (middle - 0.5 * length, middle + 0.5 * length);
    let on_map = |p: DVec2| (LEFT..RIGHT).contains(&p.x) && (WIND.top..WIND.bottom).contains(&p.y);
    if !on_map(tail) || !on_map(tip) {
        return;
    }
    pen.line(tail.to_array(), tip.to_array(), 0.005, 1.0);
    let back = -length.normalize_or_zero() * 0.022;
    for side in [0.45, -0.45] {
        let barb = tip + DVec2::from_angle(side).rotate(back);
        pen.line(tip.to_array(), barb.to_array(), 0.005, 1.0);
    }
}

fn colour(section: &Section, winds: &WindMap, place: Place) -> [u8; 3] {
    match place {
        Place::Edge => SCREEN_EDGE,
        Place::Key(colour) => colour,
        Place::Echo { across, height_km } => {
            let (gate, swept) = section.at(across, height_km);
            let base = gate
                .and_then(|gate| gate.dbz())
                .map_or(BACKGROUND, echo_colour);
            if swept { blend(base, SWEEP, 90) } else { base }
        }
        Place::Speed { across, height_km } => {
            let (gate, swept) = section.at(across, height_km);
            let speed = gate.and_then(|gate| gate.speed_m_s());
            let base = speed.map_or(BACKGROUND, speed_colour);
            if swept { blend(base, SWEEP, 90) } else { base }
        }
        Place::Wind { across, behind } => winds
            .at(f64::from(across), f64::from(behind))
            .map_or(BACKGROUND, |wind| wind_colour(wind.length() as f32)),
    }
}

/// Frames, scales and lettering for `controls`.
fn frame(size_px: u32, controls: &TailControls) -> Vec<u8> {
    let mut pen = Pen::on_square(size_px);
    let middle = 0.5 * (LEFT + RIGHT);
    pen.text("TDR X-BAND", [LEFT, -0.91], 0.07, Anchor::Start);
    let height = format!("WIND AT {} KM", controls.wind_height_km);
    pen.text(&height, [LEFT, 0.11], 0.045, Anchor::Start);
    for (panel, title) in [(ECHO, "FORE DBZ"), (SPEED, "FORE M/S")] {
        pen.text(title, [RIGHT, panel.top - 0.04], 0.045, Anchor::End);
        for mark in HEIGHT_MARKS_KM {
            let y = panel.bottom + (panel.top - panel.bottom) * mark / TOP_KM;
            pen.line([LEFT, y], [RIGHT, y], 0.003, 0.4);
            pen.text(&format!("{mark}"), [LEFT - 0.03, y], 0.04, Anchor::End);
        }
    }
    pen.text("M/S", [RIGHT, 0.11], 0.045, Anchor::End);
    for panel in [ECHO, SPEED, WIND] {
        for x in [LEFT, middle, RIGHT] {
            let strength = if x == middle { 0.3 } else { 0.8 };
            pen.line([x, panel.top], [x, panel.bottom], 0.003, strength);
        }
        for y in [panel.top, panel.bottom] {
            pen.line([LEFT, y], [RIGHT, y], 0.003, 0.8);
        }
    }
    let range = format!("{:.0}", controls.range_km);
    pen.text(&format!("-{range}"), [LEFT, 0.92], 0.045, Anchor::Start);
    pen.text("KM ACROSS", [middle, 0.92], 0.045, Anchor::Middle);
    pen.text(&format!("+{range}"), [RIGHT, 0.92], 0.045, Anchor::End);
    for (panel, marks) in [
        (ECHO, colours::ECHO_MARKS),
        (SPEED, colours::SPEED_MARKS),
        (WIND, colours::WIND_MARKS),
    ] {
        for (up, label) in marks {
            let y = panel.bottom + (panel.top - panel.bottom) * up;
            pen.text(label, [KEY.1 + 0.02, y], 0.036, Anchor::Start);
        }
    }
    pen.into_cover()
}
