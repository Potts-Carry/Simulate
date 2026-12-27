//! How high the shade of the mountains reaches over every cell of a height table.
//!
//! The heights are resampled once onto lines that run away from the sun. Along such a line
//! the edge of the shade only sinks, by the slope of the sunlight, until higher ground lifts
//! it again. One pass over the table is enough, whatever the length of the shadows.

/// Below any ground, for a cell without elevation data or without shade.
pub(super) const NOTHING_M: f32 = -2_000.0;

/// Half the angle that the sun's disc covers.
const SUN_RADIUS: f64 = 0.004_65;

/// The sunlight over a table whose columns run east and whose rows run south.
#[derive(Clone, Copy, Debug)]
pub(super) struct Light {
    /// Horizontal unit vector towards the sun, in columns and rows.
    toward: [f64; 2],
    /// Metres that light climbs per metre, from the top and the bottom of the sun's disc.
    climb: [f64; 2],
}

impl Light {
    /// The light of a sun in the direction `[east, north, up]`. `None` when it is too low or
    /// straight above, where no mountain casts a shadow.
    pub(super) fn new([east, north, up]: [f64; 3]) -> Option<Self> {
        let flat = east.hypot(north);
        if !(up > 0.005 && flat > 1e-3) {
            return None;
        }
        let elevation = up.atan2(flat);
        let climb = [1.0, -1.0].map(|edge| {
            (elevation + edge * SUN_RADIUS)
                .clamp(0.0005, std::f64::consts::FRAC_PI_2 - 0.01)
                .tan()
        });
        Some(Self {
            toward: [east / flat, -north / flat],
            climb,
        })
    }
}

/// A square table of ground heights above the sea, by rows from the north.
pub(super) struct Heights<'a> {
    pub(super) cells: &'a [f32],
    pub(super) side: usize,
    pub(super) cell_m: f64,
    pub(super) radius_m: f64,
}

impl Heights<'_> {
    /// How far the round earth has sunk below the plane through the middle of the table.
    fn drop_m(&self, [col, row]: [f64; 2]) -> f32 {
        let middle = (self.side as f64 - 1.0) * 0.5;
        let far = (col - middle).hypot(row - middle) * self.cell_m;
        (far * far / (2.0 * self.radius_m)) as f32
    }

    /// Height between two neighbours across the way of the light.
    fn between(&self, axes: Axes, along: usize, across: f64) -> Option<f32> {
        let last = self.side.checked_sub(1)?;
        if !(0.0..=last as f64).contains(&across) {
            return None;
        }
        let low = across.floor();
        let at = |cell: usize| {
            let [col, row] = axes.cell(along, cell.min(last));
            self.cells.get(row * self.side + col).copied()
        };
        let (a, b) = (at(low as usize)?, at(low as usize + 1)?);
        Some(a + (b - a) * (across - low) as f32)
    }
}

/// Which way the table is walked: always away from the sun, along columns or rows.
#[derive(Clone, Copy)]
struct Axes {
    by_columns: bool,
    backwards: bool,
    last: usize,
}

impl Axes {
    fn cell(self, along: usize, across: usize) -> [usize; 2] {
        let along = if self.backwards {
            self.last.saturating_sub(along)
        } else {
            along
        };
        if self.by_columns {
            [along, across]
        } else {
            [across, along]
        }
    }

    fn place(self, along: usize, across: f64) -> [f64; 2] {
        let [col, row] = self.cell(along, 0);
        if self.by_columns {
            [col as f64, across]
        } else {
            [across, row as f64]
        }
    }
}

/// For every cell, the height below which the whole sun is hidden and the height above which
/// all of it shows. The ground of the cell itself does not count. `beyond` answers for places
/// outside the table, given as column and row.
pub(super) fn ceilings(
    heights: &Heights<'_>,
    light: Light,
    beyond: impl Fn([f64; 2]) -> [f32; 2],
) -> Vec<[f32; 2]> {
    let side = heights.side;
    let last = side.saturating_sub(1);
    let [to_col, to_row] = light.toward;
    let by_columns = to_col.abs() >= to_row.abs();
    let (main, cross) = if by_columns {
        (to_col, to_row)
    } else {
        (to_row, to_col)
    };
    let axes = Axes {
        by_columns,
        backwards: main > 0.0,
        last,
    };
    let lean = -cross / main.abs();
    let step_m = heights.cell_m * 1.0_f64.hypot(lean);
    let sink = light.climb.map(|climb| (climb * step_m) as f32);
    let first = (-lean * last as f64).min(0.0).floor();
    let count = last + (lean.abs() * last as f64).ceil() as usize + 2;
    let mut lines = vec![[NOTHING_M; 2]; count];
    let mut out = vec![[NOTHING_M; 2]; side * side];
    for along in 0..side {
        let shift = lean * along as f64 + first;
        let outside = |across: f64| !(0.0..=last as f64).contains(&across);
        for (line, shade) in lines.iter_mut().enumerate() {
            let across = line as f64 + shift;
            if along == 0 || outside(across) {
                let place = axes.place(along, across);
                let drop = heights.drop_m(place);
                *shade = beyond(place).map(|top| top - drop);
            }
        }
        for across in 0..side {
            let line = (across as f64 - shift).max(0.0);
            let low = line.floor();
            let pair = |i: usize| lines.get(i.min(count - 1)).copied();
            let (Some(a), Some(b)) = (pair(low as usize), pair(low as usize + 1)) else {
                continue;
            };
            let [col, row] = axes.cell(along, across);
            let drop = heights.drop_m([col as f64, row as f64]);
            let t = (line - low) as f32;
            if let Some(cell) = out.get_mut(row * side + col) {
                *cell = std::array::from_fn(|edge| {
                    let [a, b] = [a, b].map(|v| v.get(edge).copied().unwrap_or(NOTHING_M));
                    (a + (b - a) * t + drop).max(NOTHING_M)
                });
            }
        }
        for (line, shade) in lines.iter_mut().enumerate() {
            let across = line as f64 + shift;
            let ground = heights
                .between(axes, along, across)
                .map_or(f32::NEG_INFINITY, |h| {
                    h - heights.drop_m(axes.place(along, across))
                });
            for (top, sink) in shade.iter_mut().zip(sink) {
                *top = top.max(ground) - sink;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
