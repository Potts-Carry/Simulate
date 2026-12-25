//! Draws the page of a made-up cockpit into PNG files: a panel with a control of every
//! kind, a panel of 190 breakers and one of four switches, with a checklist open and
//! without, on a small and a large window, a tablet held upright and a telephone. The files
//! go into the directory named on the command line.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use indicate_instrument_raster::{FrameId, FramebufferDims, RasterError, render};
use indicate_instrument_scene::SceneError;
use sim_aircraft_systems::{Cockpit, Positions};
use sim_cockpit_page::{CockpitPage, CockpitView, Drawing, PageFinger, Phase, Scale, Shape, Thing};
use sim_core::{ControlWork, SimInstant};

#[path = "../src/made_up.rs"]
#[allow(
    dead_code,
    reason = "the tests of the crate use more of it than the pictures"
)]
mod made_up;

/// Why the pictures could not be drawn.
#[derive(Debug, thiserror::Error)]
enum PictureError {
    #[error("usage: cockpit_page <output directory>")]
    Usage,
    #[error("the picture could not be written as scenes: {0:?}")]
    Scene(SceneError),
    #[error("a scene could not be painted: {0:?}")]
    Paint(RasterError),
    #[error("the control {0} was not worked")]
    Control(&'static str),
    #[error("writing {path} failed")]
    Write {
        path: PathBuf,
        #[source]
        source: image::ImageError,
    },
}

/// A surface: its name, its pixels and how many of them make a logical one.
const SURFACES: [(&str, [u32; 2], f64); 4] = [
    ("1280x800", [1280, 800], 1.0),
    ("2560x1600", [2560, 1600], 1.0),
    ("tablet", [1640, 2360], 2.0),
    ("phone", [1170, 2532], 3.0),
];

/// Where in a pixel it is looked at, so that edges come out smooth.
const SAMPLES: [[f32; 2]; 4] = [
    [-0.375, -0.125],
    [0.125, -0.375],
    [0.375, 0.125],
    [-0.125, 0.375],
];

/// `drawing` moved by a part of a pixel.
fn moved(drawing: &Drawing, [dx, dy]: [f32; 2]) -> Drawing {
    let to = |[x, y]: [f32; 2]| [x + dx, y + dy];
    let all = |points: &[[f32; 2]]| points.iter().map(|point| to(*point)).collect();
    let mut drawing = drawing.clone();
    for sheet in &mut drawing.sheets {
        for shape in &mut sheet.shapes {
            match shape {
                Shape::Box { rect, .. } => *rect = rect.moved(dx, dy),
                Shape::Disc { centre, .. } | Shape::Bow { centre, .. } => *centre = to(*centre),
                Shape::Area {
                    corners: points, ..
                }
                | Shape::Path { points, .. } => {
                    *points = all(points);
                }
                Shape::Text(text) => text.at = to(text.at),
            }
        }
    }
    drawing
}

/// Paints `drawing` over a sky-blue view, each scene over the ones before it.
fn paint(drawing: &Drawing, [width, height]: [u32; 2]) -> Result<Vec<u8>, PictureError> {
    let dims = FramebufferDims::tight(width, height);
    let bytes = width as usize * height as usize * 4;
    let mut sums = vec![0_u32; bytes];
    let mut layer = vec![0_u8; bytes];
    for sample in SAMPLES {
        let mut picture: Vec<f32> = [110.0, 150.0, 190.0, 255.0].repeat(bytes / 4);
        let moved = moved(drawing, sample);
        for scene in moved.scenes().map_err(PictureError::Scene)? {
            render(&scene, &mut layer, dims, FrameId::default()).map_err(PictureError::Paint)?;
            let (from, _) = layer.as_chunks::<4>();
            let (to, _) = picture.as_chunks_mut::<4>();
            for ([r, g, b, alpha], to) in from.iter().zip(to) {
                let share = f32::from(*alpha) / 255.0;
                for (from, to) in [r, g, b].into_iter().zip(to) {
                    *to = f32::from(*from) * share + *to * (1.0 - share);
                }
            }
        }
        for (sum, value) in sums.iter_mut().zip(&picture) {
            *sum += value.round() as u32;
        }
    }
    let samples = SAMPLES.len() as u32;
    Ok(sums
        .into_iter()
        .map(|sum| u8::try_from(sum / samples).unwrap_or(u8::MAX))
        .collect())
}

/// Some of the controls worked, so that not everything stands at rest.
fn worked(cockpit: &Cockpit) -> Result<Positions, PictureError> {
    use ControlWork::{Guard, To, ToDetent};
    let mut positions = cockpit.at_rest();
    let works = [
        ("battery", ToDetent(1)),
        ("source", ToDetent(2)),
        ("start.left", ToDetent(2)),
        ("flood", To(0.35)),
        ("thrust.left", To(28.0)),
        ("flaps", ToDetent(1)),
        ("trim", To(1.2)),
        ("caution", ToDetent(1)),
        ("standby", Guard { open: true }),
        ("standby", ToDetent(1)),
        ("light.landing", ToDetent(1)),
        ("cb.3", ToDetent(1)),
        ("cb.20", ToDetent(1)),
        ("cb.31", ToDetent(1)),
    ];
    for (name, work) in works {
        let id = cockpit.find(name).ok_or(PictureError::Control(name))?;
        cockpit
            .work(&mut positions, id, work)
            .map_err(|_| PictureError::Control(name))?;
    }
    Ok(positions)
}

fn tap(page: &mut CockpitPage, view: &CockpitView<'_>, at: [f32; 2]) {
    for phase in [Phase::Down, Phase::Up] {
        page.finger(view, SimInstant::START, PageFinger { id: 1, phase, at });
    }
}

fn write(
    folder: &Path,
    name: &str,
    page: &CockpitPage,
    view: &CockpitView<'_>,
    size: [u32; 2],
) -> Result<(), PictureError> {
    let pixels = paint(&page.draw(view), size)?;
    let path = folder.join(format!("{name}.png"));
    let [width, height] = size;
    image::save_buffer(&path, &pixels, width, height, image::ColorType::Rgba8)
        .map_err(|source| PictureError::Write { path, source })
}

fn main() -> Result<(), PictureError> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or(PictureError::Usage)?);
    let cockpit = made_up::cockpit();
    let positions = worked(&cockpit)?;
    let (signals, told) = made_up::signals();
    let view = CockpitView {
        cockpit: &cockpit,
        positions: &positions,
        signals: &signals,
        told: &told,
    };
    let find = |name| {
        cockpit
            .find(name)
            .map(Thing::Control)
            .ok_or(PictureError::Control(name))
    };
    for (surface, size, factor) in SURFACES {
        let [width, height] = size.map(|px| px as f32);
        let lists = Arc::from(made_up::checklists());
        let mut page = CockpitPage::new(lists, [width, height], Scale::of_window(factor));
        page.update(&view, SimInstant::START);
        write(&folder, &format!("{surface}_kinds"), &page, &view, size)?;
        // The list is opened, and the cabin dump, whose cover is shut, is touched: the page
        // says why nothing happens.
        page.open_list(0);
        page.update(&view, SimInstant::START);
        page.show(&view, find("dump")?);
        if let Some(face) = page.targets_of(&view, find("dump")?).last() {
            tap(&mut page, &view, face.centre());
        }
        write(&folder, &format!("{surface}_list"), &page, &view, size)?;
        // The emergency list points at the thrust lever.
        page.open_list(2);
        page.show(&view, find("thrust.left")?);
        write(&folder, &format!("{surface}_levers"), &page, &view, size)?;
        page.show(&view, find("cb.0")?);
        write(&folder, &format!("{surface}_breakers"), &page, &view, size)?;
        page.show(&view, find("light.taxi")?);
        write(&folder, &format!("{surface}_four"), &page, &view, size)?;
    }
    Ok(())
}
