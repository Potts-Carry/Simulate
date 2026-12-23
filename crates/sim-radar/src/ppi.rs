//! The plan position indicator: the scope the crew looks at.

use std::ops::Range;

use crate::{RadarControls, RadarError, Radial, WeatherRadar};

mod lettering;
#[cfg(test)]
mod tests;

use lettering::{Anchor, Pen};

/// Smallest and largest side of a scope picture, pixels.
const SIDE_PX: (u32, u32) = (64, 4096);
/// Radius of the scope in units of half the picture's side.
const RIM: f64 = 0.77;
/// Range rings, the rim included.
const RINGS: u32 = 4;
/// Echo colours: the least reading in dBZ, then sRGB.
const COLOURS: [(f32, [u8; 3]); 8] = [
    (20.0, [0, 92, 40]),
    (25.0, [0, 150, 60]),
    (30.0, [92, 200, 74]),
    (35.0, [238, 224, 70]),
    (40.0, [240, 158, 44]),
    (45.0, [222, 48, 40]),
    (50.0, [168, 22, 70]),
    (55.0, [214, 84, 214]),
];
const BACKGROUND: [u8; 3] = [3, 6, 5];
const SCREEN_EDGE: [u8; 3] = [0, 0, 0];
const INK: [u8; 3] = [150, 214, 178];
const SWEEP: [u8; 3] = [186, 255, 210];

/// Which way the top of the scope faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScopeUp {
    /// True north.
    North,
    /// The aircraft's nose, on this true heading in degrees.
    Heading(f64),
}

/// How a scope picture is laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PpiStyle {
    /// Side of the square picture, pixels.
    pub size_px: u32,
    /// Name lettered over the scope; capitals, digits and `-+./` are drawn.
    pub title: String,
}

impl Default for PpiStyle {
    fn default() -> Self {
        Self {
            size_px: 768,
            title: String::from("LF RADAR"),
        }
    }
}

/// One pixel's place on the scope.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    /// Clockwise from the top in turns, and out from the middle in radii.
    Scope {
        turn: f32,
        out: f32,
    },
    Outside,
}

/// Draws a [`WeatherRadar`] as a square sRGB picture and keeps the work that
/// does not change between frames.
#[derive(Debug, Clone)]
pub struct PpiScreen {
    style: PpiStyle,
    places: Vec<Place>,
    /// Rings, aircraft and lettering: how much ink covers each pixel.
    ink: Vec<u8>,
    inked_for: Option<RadarControls>,
    rgba8: Vec<u8>,
}

impl PpiScreen {
    /// A blank scope laid out like `style`.
    pub fn new(style: PpiStyle) -> Result<Self, RadarError> {
        let (min_px, max_px) = SIDE_PX;
        if !(min_px..=max_px).contains(&style.size_px) {
            return Err(RadarError::InvalidScreen {
                size_px: style.size_px,
                min_px,
                max_px,
            });
        }
        let half = f64::from(style.size_px) * 0.5;
        let places: Vec<Place> = (0..style.size_px)
            .flat_map(|row| (0..style.size_px).map(move |column| (row, column)))
            .map(|(row, column)| {
                let right = (f64::from(column) + 0.5) / half - 1.0;
                let up = 1.0 - (f64::from(row) + 0.5) / half;
                let out = libm::hypot(right, up) / RIM;
                if out >= 1.0 {
                    return Place::Outside;
                }
                let turn = libm::atan2(right, up) / core::f64::consts::TAU;
                Place::Scope {
                    turn: turn.rem_euclid(1.0) as f32,
                    out: out as f32,
                }
            })
            .collect();
        let pixels = places.len();
        Ok(Self {
            style,
            places,
            ink: vec![0; pixels],
            inked_for: None,
            rgba8: vec![255; pixels * 4],
        })
    }

    /// Side of the picture, pixels.
    #[must_use]
    pub fn size_px(&self) -> u32 {
        self.style.size_px
    }

    /// Draws `radar` and returns its rows from the top, RGBA8, opaque.
    pub fn draw(&mut self, radar: &WeatherRadar, up: ScopeUp) -> &[u8] {
        self.draw_rows(radar, up, 0..self.style.size_px)
    }

    /// Draws and returns only `rows` of the picture, counted from the top, so
    /// a host can spread one picture over several frames. Rows below the
    /// picture are left out.
    pub fn draw_rows(&mut self, radar: &WeatherRadar, up: ScopeUp, rows: Range<u32>) -> &[u8] {
        let controls = radar.controls();
        if self.inked_for != Some(controls) {
            self.ink = ink(&self.style, &controls);
            self.inked_for = Some(controls);
        }
        let side = self.style.size_px;
        let end = rows.end.min(side);
        let start = rows.start.min(end);
        let span = (start * side) as usize..(end * side) as usize;
        let paint = Paint::of(radar, up, &controls);
        let places = self.places.get(span.clone()).unwrap_or_default();
        let ink = self.ink.get(span.clone()).unwrap_or_default();
        let bytes = span.start * 4..span.end * 4;
        let rgba = self.rgba8.get_mut(bytes).unwrap_or_default();
        for ((pixel, place), ink) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(places).zip(ink) {
            let [r, g, b] = blend(paint.colour(radar, *place), INK, *ink);
            *pixel = [r, g, b, 255];
        }
        rgba
    }
}

/// What every pixel of one picture shares.
struct Paint {
    top_deg: f64,
    range_m: f64,
    gain_db: f64,
    antenna_deg: Option<f64>,
    step_deg: f64,
}

impl Paint {
    fn of(radar: &WeatherRadar, up: ScopeUp, controls: &RadarControls) -> Self {
        Self {
            top_deg: match up {
                ScopeUp::Heading(heading_deg) if heading_deg.is_finite() => heading_deg,
                ScopeUp::North | ScopeUp::Heading(_) => 0.0,
            },
            range_m: controls.range_nm * crate::METERS_PER_NAUTICAL_MILE,
            gain_db: controls.gain_db,
            antenna_deg: radar.newest_radial().map(|radial| radial.azimuth_deg),
            step_deg: 360.0 / f64::from(radar.spec().radials_per_turn.max(1)),
        }
    }

    fn colour(&self, radar: &WeatherRadar, place: Place) -> [u8; 3] {
        let Place::Scope { turn, out } = place else {
            return SCREEN_EDGE;
        };
        let bearing_deg = f64::from(turn) * 360.0 + self.top_deg;
        let radial = radar.radial_toward(bearing_deg);
        let base = echo_colour(radial, f64::from(out) * self.range_m, self.gain_db);
        let swept = self
            .antenna_deg
            .is_some_and(|antenna| under_sweep(antenna, bearing_deg, self.step_deg));
        if swept { blend(base, SWEEP, 90) } else { base }
    }
}

/// Whether `bearing_deg` lies in the radial the antenna painted last.
fn under_sweep(antenna_deg: f64, bearing_deg: f64, step_deg: f64) -> bool {
    let off = (bearing_deg - antenna_deg + 180.0).rem_euclid(360.0) - 180.0;
    off.abs() <= 0.5 * step_deg
}

fn echo_colour(radial: Option<&Radial>, range_m: f64, gain_db: f64) -> [u8; 3] {
    let Some(dbz) = radial.and_then(|radial| radial.dbz_at(range_m)) else {
        return BACKGROUND;
    };
    let shown = dbz + gain_db as f32;
    COLOURS
        .iter()
        .rev()
        .find(|(least, _)| shown >= *least)
        .map_or(BACKGROUND, |(_, colour)| *colour)
}

fn blend(under: [u8; 3], over: [u8; 3], cover: u8) -> [u8; 3] {
    let cover = u32::from(cover);
    let mut mixed = under;
    for (channel, top) in mixed.iter_mut().zip(over) {
        let sum = u32::from(*channel) * (255 - cover) + u32::from(top) * cover;
        *channel = (sum / 255).min(255) as u8;
    }
    mixed
}

/// A distance to a hundredth of a mile, without idle zeros: a scope set to 25
/// miles has its rings 6.25 apart.
fn miles(nm: f64) -> String {
    let text = format!("{nm:.2}");
    String::from(text.trim_end_matches('0').trim_end_matches('.'))
}

/// Rings, aircraft and lettering for `controls`.
fn ink(style: &PpiStyle, controls: &RadarControls) -> Vec<u8> {
    let mut pen = Pen::on_square(style.size_px);
    for ring in 1..=RINGS {
        let strength = if ring == RINGS { 0.85 } else { 0.38 };
        pen.circle(RIM * f64::from(ring) / f64::from(RINGS), 0.0035, strength);
    }
    pen.line([0.0, -0.032], [0.0, 0.032], 0.007, 1.0);
    pen.line([-0.032, 0.0], [0.032, 0.0], 0.007, 1.0);
    pen.text(&style.title, [0.0, -0.87], 0.085, Anchor::Middle);
    let range = format!("RNG {} NM", miles(controls.range_nm));
    pen.text(&range, [-0.95, 0.89], 0.075, Anchor::Start);
    let tilt = format!("TILT {:+.1}", controls.tilt_deg);
    pen.text(&tilt, [0.95, 0.89], 0.075, Anchor::End);
    if controls.gain_db != 0.0 {
        let gain = format!("GAIN {:+.0}", controls.gain_db);
        pen.text(&gain, [0.95, -0.87], 0.06, Anchor::End);
    }
    let rings = format!("RINGS {}", miles(controls.range_nm / f64::from(RINGS)));
    pen.text(&rings, [-0.95, -0.87], 0.06, Anchor::Start);
    pen.into_cover()
}
