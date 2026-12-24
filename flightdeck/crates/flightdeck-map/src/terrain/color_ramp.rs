//! Colours by elevation for terrain and buildings in synthetic vision, as MapLibre expressions.

use serde_json::{Value, json};

use super::awareness::{HazardElevations, is_ground_inhibited};

/// Step the aircraft's height is rounded to, about 50 ft, so that a climb does not redraw the
/// terrain on every frame.
const ALTITUDE_STEP_M: f64 = 15.0;
/// Height assumed while the aircraft's is unknown.
const FALLBACK_ALTITUDE_M: f64 = 300.0;
/// In the relative view, terrain less than this below the aircraft, 2,000 ft, is green.
const RELATIVE_GREEN_BELOW_M: f64 = 609.6;
/// The change from terrain colour to caution colour takes this much elevation.
const BLEND_M: f64 = 15.0;
/// MapLibre needs stops that rise.
const MIN_STOP_GAP_M: f64 = 0.5;

type Rgb = [u8; 3];

const CAUTION_START: Rgb = [0xd9, 0x9b, 0x18];
const CAUTION_PEAK: Rgb = [0xf5, 0x9e, 0x0b];
const WARNING_START: Rgb = [0xdc, 0x26, 0x26];
const WARNING_PEAK: Rgb = [0x99, 0x1b, 0x1b];
const BUILDING_WARNING_PEAK: Rgb = [0xef, 0x44, 0x44];
const BUILDING_LOW: Rgb = [0x4f, 0x63, 0x78];
const BUILDING_HIGH: Rgb = [0x7b, 0x93, 0xab];
const WATER: Rgb = [0x14, 0x3a, 0x66];
const FAR_BELOW: Rgb = [0x20, 0x2a, 0x36];
const GREEN_LOW: Rgb = [0x2c, 0x6a, 0x3e];
const GREEN_HIGH: Rgb = [0x3a, 0x7d, 0x4a];

/// Terrain colours of a relief map.
const RELIEF: [(f64, Rgb); 11] = [
    (-500.0, WATER),
    (0.2, WATER),
    (1.0, [0x33, 0x59, 0x3a]),
    (150.0, [0x3f, 0x67, 0x41]),
    (450.0, [0x59, 0x75, 0x46]),
    (900.0, [0x7c, 0x7d, 0x4f]),
    (1_500.0, [0x98, 0x7c, 0x52]),
    (2_300.0, [0x94, 0x69, 0x49]),
    (3_200.0, [0x7c, 0x65, 0x56]),
    (4_200.0, [0x8b, 0x88, 0x85]),
    (5_500.0, [0xc4, 0xcb, 0xd2]),
];

/// How terrain that is no hazard is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainColorMode {
    /// By its elevation, like a relief map.
    Relief,
    /// By how far it is below the aircraft.
    Relative,
}

/// The aircraft's height and the ground below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AircraftHeight {
    /// Height above mean sea level in metres.
    pub altitude_msl_m: f64,
    /// Elevation of the ground below in metres, when it is known.
    pub ground_elevation_m: Option<f64>,
}

impl AircraftHeight {
    fn is_ground_inhibited(self) -> bool {
        is_ground_inhibited(self.altitude_msl_m, self.ground_elevation_m)
    }
}

/// One colour of a ramp.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ColorStop {
    elevation_m: f64,
    color: Rgb,
}

/// `altitude_msl_m` rounded to the step the colours change by.
#[must_use]
pub fn quantized_altitude_m(altitude_msl_m: f64) -> f64 {
    if !altitude_msl_m.is_finite() {
        return FALLBACK_ALTITUDE_M;
    }
    (altitude_msl_m.clamp(-450.0, 25_000.0) / ALTITUDE_STEP_M).round() * ALTITUDE_STEP_M
}

/// A `color-relief-color` expression that colours terrain for an aircraft at `height`.
#[must_use]
pub fn terrain_color_expression(mode: TerrainColorMode, height: AircraftHeight) -> Value {
    expression(&terrain_stops(mode, height))
}

/// A `fill-extrusion-color` expression that colours buildings for an aircraft at `height`.
#[must_use]
pub fn building_color_expression(height: AircraftHeight) -> Value {
    expression(&building_stops(height))
}

fn terrain_stops(mode: TerrainColorMode, height: AircraftHeight) -> Vec<ColorStop> {
    let altitude_m = quantized_altitude_m(height.altitude_msl_m);
    let is_inhibited = height.is_ground_inhibited();
    let limits = HazardElevations::at(altitude_m, is_inhibited);
    let mut raw = match mode {
        TerrainColorMode::Relief => relief_below(limits.caution_m - BLEND_M),
        TerrainColorMode::Relative if is_inhibited => green_below(limits.caution_m - BLEND_M),
        TerrainColorMode::Relative => relative_below(altitude_m, limits.caution_m),
    };
    raw.extend(hazard_stops(altitude_m, limits, is_inhibited, WARNING_PEAK));
    rising(raw)
}

fn building_stops(height: AircraftHeight) -> Vec<ColorStop> {
    let altitude_m = quantized_altitude_m(height.altitude_msl_m);
    let is_inhibited = height.is_ground_inhibited();
    let limits = HazardElevations::at(altitude_m, is_inhibited);
    let mut raw = vec![
        (-500.0, BUILDING_LOW),
        (limits.caution_m - BLEND_M, BUILDING_HIGH),
    ];
    raw.extend(hazard_stops(
        altitude_m,
        limits,
        is_inhibited,
        BUILDING_WARNING_PEAK,
    ));
    rising(raw)
}

/// Caution and warning colours, which get stronger towards the aircraft and above it.
fn hazard_stops(
    altitude_m: f64,
    limits: HazardElevations,
    is_inhibited: bool,
    peak: Rgb,
) -> [(f64, Rgb); 4] {
    let (caution_peak_m, warning_peak_m) = if is_inhibited {
        (limits.warning_m - 30.0, altitude_m + 450.0)
    } else {
        (limits.warning_m - 6.0, altitude_m + 350.0)
    };
    [
        (limits.caution_m, CAUTION_START),
        (caution_peak_m, CAUTION_PEAK),
        (limits.warning_m, WARNING_START),
        (warning_peak_m, peak),
    ]
}

fn relief_below(top_m: f64) -> Vec<(f64, Rgb)> {
    RELIEF
        .into_iter()
        .filter(|(elevation_m, _)| *elevation_m < top_m - MIN_STOP_GAP_M)
        .chain([(top_m, relief_color(top_m))])
        .collect()
}

fn green_below(top_m: f64) -> Vec<(f64, Rgb)> {
    let mut raw = land_above_water(top_m, GREEN_LOW);
    raw.push((top_m, GREEN_HIGH));
    raw
}

fn relative_below(altitude_m: f64, caution_m: f64) -> Vec<(f64, Rgb)> {
    let green_m = altitude_m - RELATIVE_GREEN_BELOW_M;
    let far_below_m = green_m - BLEND_M;
    let mut raw = land_above_water(far_below_m, FAR_BELOW);
    raw.extend([
        (far_below_m, FAR_BELOW),
        (green_m, GREEN_LOW),
        (caution_m - 8.0, GREEN_HIGH),
    ]);
    raw
}

/// Water, and `land` from the shore up, when the colours above start higher than that.
fn land_above_water(next_m: f64, land: Rgb) -> Vec<(f64, Rgb)> {
    if next_m > 1.0 {
        vec![(-500.0, WATER), (0.2, WATER), (1.0, land)]
    } else {
        Vec::new()
    }
}

fn relief_color(elevation_m: f64) -> Rgb {
    let mut below = None;
    for (stop_m, color) in RELIEF {
        if elevation_m <= stop_m {
            return below.map_or(color, |(below_m, below_color)| {
                mix(
                    below_color,
                    color,
                    (elevation_m - below_m) / (stop_m - below_m),
                )
            });
        }
        below = Some((stop_m, color));
    }
    below.map_or(WATER, |(_, color)| color)
}

fn mix([r0, g0, b0]: Rgb, [r1, g1, b1]: Rgb, share: f64) -> Rgb {
    let channel = |from: u8, to: u8| {
        let (from, to) = (f64::from(from), f64::from(to));
        (from + (to - from) * share).round().clamp(0.0, 255.0) as u8
    };
    [channel(r0, r1), channel(g0, g1), channel(b0, b1)]
}

/// Lifts each stop that is not above the one before it.
fn rising(raw: Vec<(f64, Rgb)>) -> Vec<ColorStop> {
    let mut stops: Vec<ColorStop> = Vec::with_capacity(raw.len());
    for (elevation_m, color) in raw {
        let elevation_m = stops.last().map_or(elevation_m, |last| {
            elevation_m.max(last.elevation_m + MIN_STOP_GAP_M)
        });
        stops.push(ColorStop { elevation_m, color });
    }
    stops
}

fn expression(stops: &[ColorStop]) -> Value {
    let mut parts = vec![
        json!("interpolate"),
        json!(["linear"]),
        json!(["elevation"]),
    ];
    for stop in stops {
        let [r, g, b] = stop.color;
        parts.push(json!((stop.elevation_m * 100.0).round() / 100.0));
        parts.push(json!(format!("#{r:02x}{g:02x}{b:02x}")));
    }
    Value::Array(parts)
}

#[cfg(test)]
mod tests;
