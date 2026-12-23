//! Instruments of a Lockheed P-3 flight deck, drawn here as Indicate scenes and
//! mounted as rigid plates like the light-aircraft set.
//!
//! Layout and lettering follow photographs of NOAA's N42RF and of US Navy P-3C
//! panels. Each pilot has two square electronic displays side by side, the
//! compass rose to the left of the attitude picture. The round gauges beside
//! them are painted. The drawings are the simulator's own.

use std::sync::OnceLock;

use indicate_instrument_scene::{
    LayerId, MAX_SCENE_BYTES, SceneError, SceneWriter, validate_layers,
};

use super::{Drive, Plate, Surface};

mod attitude;
mod gauges;
mod paint;
mod situation;
use paint::Brush;

type Draw = fn(&mut Brush<'_, '_>) -> Result<(), SceneError>;

/// One drawing and how it is mounted. Lengths are as on [`Plate`].
struct Sheet {
    surface: Surface,
    drive: Drive,
    height_mm: f32,
    radius: f32,
    draw: Draw,
}

impl Sheet {
    const fn face(draw: Draw) -> Self {
        Self {
            surface: Surface::Face,
            drive: Drive::Fixed,
            height_mm: 0.,
            radius: 1.,
            draw,
        }
    }

    const fn disc(drive: Drive, height_mm: f32, radius: f32, draw: Draw) -> Self {
        Self {
            surface: Surface::Disc,
            drive,
            height_mm,
            radius,
            draw,
        }
    }

    const fn raised(drive: Drive, height_mm: f32, draw: Draw) -> Self {
        Self {
            surface: Surface::Relief,
            drive,
            height_mm,
            radius: 1.,
            draw,
        }
    }

    fn scene(&self, buffer: &mut [u8]) -> Option<Vec<u8>> {
        let mut writer = SceneWriter::new(buffer).ok()?;
        writer.begin_layer(LayerId::Tapes).ok()?;
        (self.draw)(&mut Brush(&mut writer)).ok()?;
        writer.end_layer(LayerId::Tapes).ok()?;
        let used = writer.finish();
        let scene = buffer.get(..used)?.to_vec();
        validate_layers(&scene).ok()?;
        Some(scene)
    }
}

struct Instrument {
    id: &'static str,
    /// Whether the picture gives off its own light.
    lit: bool,
    sheets: &'static [Sheet],
}

const INSTRUMENTS: [Instrument; 9] = [
    Instrument {
        id: "attitude-display",
        lit: true,
        sheets: attitude::DISPLAY,
    },
    Instrument {
        id: "situation-display",
        lit: true,
        sheets: situation::DISPLAY,
    },
    Instrument {
        id: "standby-attitude",
        lit: false,
        sheets: attitude::STANDBY,
    },
    Instrument {
        id: "radar-altimeter",
        lit: false,
        sheets: gauges::RADAR_ALTIMETER,
    },
    Instrument {
        id: "angle-of-attack",
        lit: false,
        sheets: gauges::INCIDENCE,
    },
    Instrument {
        id: "flap-position",
        lit: false,
        sheets: gauges::FLAPS,
    },
    Instrument {
        id: "air-temperature",
        lit: false,
        sheets: gauges::AIR_TEMPERATURE,
    },
    Instrument {
        id: "brake-pressure",
        lit: false,
        sheets: gauges::BRAKE_PRESSURE,
    },
    Instrument {
        id: "gear-position",
        lit: false,
        sheets: gauges::GEAR,
    },
];

struct Book {
    scenes: Vec<Vec<u8>>,
    profiles: Vec<(&'static str, Vec<Plate>)>,
}

fn book() -> Option<&'static Book> {
    static BOOK: OnceLock<Option<Book>> = OnceLock::new();
    BOOK.get_or_init(draw).as_ref()
}

fn draw() -> Option<Book> {
    let mut buffer = vec![0; MAX_SCENE_BYTES];
    let mut scenes = Vec::new();
    let mut profiles = Vec::new();
    for instrument in &INSTRUMENTS {
        let mut plates = Vec::new();
        for sheet in instrument.sheets {
            plates.push(Plate {
                surface: sheet.surface,
                height_mm: sheet.height_mm,
                radius: sheet.radius,
                drive: sheet.drive,
                start: 0,
                end: 0,
                drawing: Some(scenes.len()),
                lit: instrument.lit,
            });
            scenes.push(sheet.scene(&mut buffer)?);
        }
        profiles.push((instrument.id, plates));
    }
    Some(Book { scenes, profiles })
}

/// The drawing numbered `index`.
pub(super) fn scene(index: usize) -> Option<&'static [u8]> {
    book()?.scenes.get(index).map(Vec::as_slice)
}

/// The plates of the instrument called `name`.
pub(super) fn profile(name: &str) -> Option<&'static [Plate]> {
    book()?
        .profiles
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, plates)| plates.as_slice())
}

#[cfg(test)]
mod tests;
