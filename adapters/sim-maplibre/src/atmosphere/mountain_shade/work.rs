//! Making the tables in small steps: on a thread of its own, or a few steps in each frame
//! where there are no threads.

use super::{
    ground::{Ground, SIDE, Sources, Survey},
    sweep::{Heights, Light, NOTHING_M, ceilings},
};
use std::sync::Arc;

/// Steps in a frame without threads. A step is one map tile or one sweep.
#[cfg(target_arch = "wasm32")]
const STEPS: usize = 6;

/// The ground of one table: known from before, or still to be read.
pub(super) enum Task {
    Known(Arc<Ground>),
    Read(Box<Survey>),
}

impl Task {
    pub(super) fn read(sources: Sources) -> Self {
        Self::Read(Box::new(Survey::new(sources)))
    }
}

/// Finished tables, ready for the graphics card.
pub(super) struct Shade {
    pub(super) grounds: [Arc<Ground>; 2],
    pub(super) sun: glam::DVec3,
    /// The height that the stored heights count from.
    pub(super) base_m: f32,
    pub(super) texels: [Vec<[u16; 2]>; 2],
}

/// Tables in the making. The wide one comes first, the near one starts from its shade.
pub(super) struct Work {
    waiting: std::vec::IntoIter<(Task, f64)>,
    current: Option<(Task, f64)>,
    done: Vec<(Arc<Ground>, Vec<[f32; 2]>)>,
    sun: glam::DVec3,
    light: Light,
    radius_m: f64,
}

impl Work {
    pub(super) fn new(
        tasks: [(Task, f64); 2],
        sun: glam::DVec3,
        light: Light,
        radius_m: f64,
    ) -> Self {
        Self {
            waiting: Vec::from(tasks).into_iter(),
            current: None,
            done: Vec::with_capacity(2),
            sun,
            light,
            radius_m,
        }
    }

    /// Does a little. Gives the tables when all is done.
    fn step(&mut self) -> Option<Shade> {
        match self.current.take().or_else(|| self.waiting.next()) {
            Some((Task::Read(mut survey), cell_m)) => {
                let task = if survey.step() {
                    Task::Read(survey)
                } else {
                    Task::Known(Arc::new(survey.finish()))
                };
                self.current = Some((task, cell_m));
                None
            }
            Some((Task::Known(ground), cell_m)) => {
                let tops = self.sweep(&ground, cell_m);
                self.done.push((ground, tops));
                None
            }
            None => self.finish(),
        }
    }

    fn sweep(&self, ground: &Ground, cell_m: f64) -> Vec<[f32; 2]> {
        let heights = Heights {
            cells: &ground.cells,
            side: SIDE,
            cell_m,
            radius_m: self.radius_m,
        };
        let wide = self.done.first();
        ceilings(&heights, self.light, |cell| {
            wide.map_or([NOTHING_M; 2], |(around, tops)| {
                sample(tops, around.region.locate(ground.region.position(cell)))
            })
        })
    }

    fn finish(&mut self) -> Option<Shade> {
        let done: [_; 2] = std::mem::take(&mut self.done).try_into().ok()?;
        let [(wide, wide_tops), (near, near_tops)] = done;
        let base_m = middle(&wide.cells);
        let texels = [wide_tops, near_tops].map(|tops| {
            tops.iter()
                .map(|top| top.map(|height| half(height - base_m)))
                .collect()
        });
        Some(Shade {
            grounds: [wide, near],
            sun: self.sun,
            base_m,
            texels,
        })
    }
}

/// Middle between the lowest and the highest ground, where half floats are the most exact.
fn middle(cells: &[f32]) -> f32 {
    let known = cells.iter().copied().filter(|h| *h > NOTHING_M);
    let (low, high) = known.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), h| {
        (low.min(h), high.max(h))
    });
    if low <= high { 0.5 * (low + high) } else { 0.0 }
}

/// The shade at a place of the wide table, blended between its cells.
fn sample(tops: &[[f32; 2]], [u, v]: [f64; 2]) -> [f32; 2] {
    let last = (SIDE - 1) as f64;
    let [x, y] = [u, v].map(|at| at * SIDE as f64 - 0.5);
    if !((0.0..=last).contains(&x) && (0.0..=last).contains(&y)) {
        return [NOTHING_M; 2];
    }
    let (col, row) = (x.floor(), y.floor());
    let (tx, ty) = ((x - col) as f32, (y - row) as f32);
    let at = |dx: usize, dy: usize| {
        let col = (col as usize + dx).min(SIDE - 1);
        let row = (row as usize + dy).min(SIDE - 1);
        tops.get(row * SIDE + col)
            .copied()
            .unwrap_or([NOTHING_M; 2])
    };
    let mix = |[a, b]: [f32; 2], [c, d]: [f32; 2], t: f32| [a + (c - a) * t, b + (d - b) * t];
    mix(mix(at(0, 0), at(1, 0), tx), mix(at(0, 1), at(1, 1), tx), ty)
}

/// A half float, rounded to the nearest. Heights stay far inside of its range.
fn half(value: f32) -> u16 {
    const TWO_TO_MINUS_112: f32 = f32::from_bits(0x0780_0000);
    let size = value.abs().min(65_000.0) * TWO_TO_MINUS_112;
    let bits = size.to_bits().wrapping_add(0x1000) >> 13;
    let sign = if value < 0.0 { 0x8000 } else { 0 };
    bits as u16 | sign
}

/// Work that goes on beside the drawing.
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct Running(std::sync::mpsc::Receiver<Shade>);

#[cfg(not(target_arch = "wasm32"))]
impl Running {
    pub(super) fn start(mut work: Work) -> Option<Self> {
        let (give, take) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("mountain shade".into())
            .spawn(move || {
                let shade = loop {
                    if let Some(shade) = work.step() {
                        break shade;
                    }
                };
                // Nobody waits any more after the view was closed.
                give.send(shade).ok();
            })
            .ok()?;
        Some(Self(take))
    }

    pub(super) fn poll(&mut self) -> Option<Shade> {
        self.0.try_recv().ok()
    }
}

/// Work that takes a few steps in each frame.
#[cfg(target_arch = "wasm32")]
pub(super) struct Running(Work);

#[cfg(target_arch = "wasm32")]
impl Running {
    pub(super) fn start(work: Work) -> Option<Self> {
        Some(Self(work))
    }

    pub(super) fn poll(&mut self) -> Option<Shade> {
        (0..STEPS).find_map(|_| self.0.step())
    }
}

#[cfg(test)]
mod tests;
