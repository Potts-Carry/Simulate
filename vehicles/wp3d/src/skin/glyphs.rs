//! Zero-allocation bold condensed squared-corner uppercase vector typography
//! matching the classic NOAA `"UNITED STATES DEPT. OF COMMERCE"`, `"NOAA"`,
//! `"N43RF"`, `"N42RF"`, and safety stencil lettering (Eurostile Bold Condensed
//! / US Federal Aircraft Block style).

use glam::Vec2;

type Poly = &'static [[f32; 2]];
type Strokes = &'static [Poly];

/// Proportions of one painted line of lettering, in glyph heights.
///
/// Letters are widened by scaling their skeleton only: distances stay in true heights, so a
/// wide title keeps the same stroke thickness on uprights and crossbars.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lettering {
    /// Horizontal scale of the letter skeletons.
    pub(crate) x_scale: f32,
    /// Clear distance between neighbouring letter skeletons.
    pub(crate) gap: f32,
    /// Advance of a word space.
    pub(crate) space: f32,
}

impl Lettering {
    /// Condensed stencil block used by small placards.
    pub(crate) const STENCIL: Self = Self {
        x_scale: 1.0,
        gap: 0.24,
        space: 0.42,
    };

    fn cell_width(self, ch: char) -> f32 {
        self.x_scale
            * match ch {
                ' ' => 0.0,
                '.' => 0.16,
                '-' => 0.32,
                'I' | '1' => 0.24,
                'M' | 'W' => 0.64,
                _ => 0.52,
            }
    }

    fn advance(self, ch: char) -> f32 {
        if ch == ' ' {
            self.space
        } else {
            self.cell_width(ch) + self.gap
        }
    }

    /// Skeleton width of `text`, in glyph heights.
    pub(crate) fn width(self, text: &str) -> f32 {
        let total: f32 = text.chars().map(|ch| self.advance(ch)).sum();
        let last_gap = text
            .chars()
            .last()
            .map_or(0.0, |ch| self.advance(ch) - self.cell_width(ch));
        (total - last_gap).max(0.0)
    }

    /// Signed distance from `p` to the painted outline of `text`, negative inside the paint, for
    /// strokes `2 * half` thick. Lengths are in glyph heights, with the origin at the bottom-left
    /// of the baseline skeleton and the text reading along `+x`.
    pub(crate) fn outline_distance(self, text: &str, p: Vec2, half: f32) -> f32 {
        if p.y < -0.35 || p.y > 1.35 {
            return f32::INFINITY;
        }
        let mut cursor_x = 0.0_f32;
        let mut best = f32::INFINITY;
        for ch in text.chars() {
            let lx = p.x - cursor_x;
            let width = self.cell_width(ch);
            if ch != ' ' && lx >= -0.30 && lx <= width + 0.30 {
                let local = Vec2::new(lx, p.y);
                // The glyph's own box trims the points of its slanted strokes square.
                let middle = Vec2::new(0.5 * width, 0.5);
                let trim = box_distance(local - middle, middle + Vec2::splat(half));
                best = best.min(glyph_outline(ch, local, self.x_scale, half).max(trim));
            }
            cursor_x += self.advance(ch);
        }
        best
    }
}

fn box_distance(p: Vec2, half: Vec2) -> f32 {
    let q = p.abs() - half;
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
}

/// Signed distance to the union of a glyph's square-ended, mitred strokes.
fn glyph_outline(ch: char, p: Vec2, x_scale: f32, half: f32) -> f32 {
    let widen = Vec2::new(x_scale, 1.0);
    if ch == '.' {
        // A square one stroke wide, standing on the letters' lower edge.
        return box_distance(p - Vec2::new(0.08, 0.0) * widen, Vec2::splat(half));
    }
    let mut best = f32::INFINITY;
    for stroke in glyph_strokes(ch) {
        let at = |i: usize| stroke.get(i).map(|&q| Vec2::from(q) * widen);
        let last = stroke.len().saturating_sub(1);
        let closed = last > 1 && stroke.first() == stroke.last();
        for i in 0..last {
            let (Some(a), Some(b)) = (at(i), at(i.wrapping_add(1))) else {
                continue;
            };
            let before = if i > 0 {
                at(i.wrapping_sub(1))
            } else {
                at(last.wrapping_sub(1)).filter(|_| closed)
            };
            let after = if i.wrapping_add(1) < last {
                at(i.wrapping_add(2))
            } else {
                at(1).filter(|_| closed)
            };
            let along = (b - a).normalize_or(Vec2::X);
            let start = stroke_overrun(before.map(|q| a - q), along, a.y, half);
            let end = stroke_overrun(after.map(|q| b - q), -along, b.y, half);
            let (from, to) = (a - along * start, b + along * end);
            let local = p - (from + to) * 0.5;
            let reach = Vec2::new(0.5 * from.distance(to), half);
            let turned = Vec2::new(local.dot(along), local.dot(along.perp()));
            best = best.min(box_distance(turned, reach));
        }
    }
    best
}

/// How far a stroke runs past its end point: to the mitre at a joint, and square to the letter's
/// top or baseline at a free end. `arriving` is the neighbouring stroke's direction.
fn stroke_overrun(arriving: Option<Vec2>, along: Vec2, y: f32, half: f32) -> f32 {
    let slanted = along.x.abs() > 0.05 && along.y.abs() > 0.05;
    let on_edge = y < 1e-3 || y > 1.0 - 1e-3;
    if let Some(arriving) = arriving {
        let cos = arriving.normalize_or(along).dot(along);
        let mitre = ((1.0 - cos) / (1.0 + cos).max(1e-3)).sqrt();
        if mitre <= 1.05 {
            return half * mitre;
        }
    }
    match (slanted, on_edge) {
        (true, true) => 2.2 * half,
        (true, false) => 0.0,
        (false, true) => half,
        (false, false) if along.x.abs() > 0.5 => half,
        (false, false) => 0.0,
    }
}

fn glyph_strokes(ch: char) -> Strokes {
    match ch {
        'A'..='I' => strokes_a_to_i(ch),
        'J'..='R' => strokes_j_to_r(ch),
        'S'..='Z' => strokes_s_to_z(ch),
        _ => strokes_digits_punct(ch),
    }
}

fn strokes_a_to_i(ch: char) -> Strokes {
    match ch {
        'A' => &[
            &[[0.0, 0.0], [0.22, 1.0], [0.30, 1.0], [0.52, 0.0]],
            &[[0.10, 0.33], [0.42, 0.33]],
        ],
        'B' => &[
            &[
                [0.0, 0.0],
                [0.0, 1.0],
                [0.39, 1.0],
                [0.52, 0.87],
                [0.52, 0.62],
                [0.44, 0.52],
                [0.0, 0.52],
            ],
            &[
                [0.44, 0.52],
                [0.52, 0.44],
                [0.52, 0.13],
                [0.39, 0.0],
                [0.0, 0.0],
            ],
        ],
        'C' => &[&[
            [0.52, 0.80],
            [0.52, 0.87],
            [0.39, 1.0],
            [0.13, 1.0],
            [0.0, 0.87],
            [0.0, 0.13],
            [0.13, 0.0],
            [0.39, 0.0],
            [0.52, 0.13],
            [0.52, 0.20],
        ]],
        'D' => &[&[
            [0.0, 0.0],
            [0.0, 1.0],
            [0.36, 1.0],
            [0.52, 0.82],
            [0.52, 0.18],
            [0.36, 0.0],
            [0.0, 0.0],
        ]],
        'E' => &[
            &[[0.52, 1.0], [0.0, 1.0], [0.0, 0.0], [0.52, 0.0]],
            &[[0.0, 0.52], [0.42, 0.52]],
        ],
        'F' => &[
            &[[0.52, 1.0], [0.0, 1.0], [0.0, 0.0]],
            &[[0.0, 0.52], [0.42, 0.52]],
        ],
        'G' => &[&[
            [0.52, 0.80],
            [0.52, 0.87],
            [0.39, 1.0],
            [0.13, 1.0],
            [0.0, 0.87],
            [0.0, 0.13],
            [0.13, 0.0],
            [0.39, 0.0],
            [0.52, 0.13],
            [0.52, 0.46],
            [0.26, 0.46],
        ]],
        'H' => &[
            &[[0.0, 0.0], [0.0, 1.0]],
            &[[0.52, 0.0], [0.52, 1.0]],
            &[[0.0, 0.52], [0.52, 0.52]],
        ],
        'I' => &[&[[0.12, 0.0], [0.12, 1.0]]],
        _ => &[],
    }
}

fn strokes_j_to_r(ch: char) -> Strokes {
    match ch {
        'J' => &[&[
            [0.52, 1.0],
            [0.52, 0.13],
            [0.39, 0.0],
            [0.13, 0.0],
            [0.0, 0.13],
            [0.0, 0.24],
        ]],
        'K' => &[
            &[[0.0, 0.0], [0.0, 1.0]],
            &[[0.52, 1.0], [0.02, 0.48], [0.52, 0.0]],
        ],
        'L' => &[&[[0.0, 1.0], [0.0, 0.0], [0.52, 0.0]]],
        'M' => &[&[
            [0.0, 0.0],
            [0.0, 1.0],
            [0.32, 0.34],
            [0.64, 1.0],
            [0.64, 0.0],
        ]],
        'N' => &[&[[0.0, 0.0], [0.0, 1.0], [0.52, 0.0], [0.52, 1.0]]],
        'O' => &[&[
            [0.13, 1.0],
            [0.39, 1.0],
            [0.52, 0.87],
            [0.52, 0.13],
            [0.39, 0.0],
            [0.13, 0.0],
            [0.0, 0.13],
            [0.0, 0.87],
            [0.13, 1.0],
        ]],
        'P' => &[&[
            [0.0, 0.0],
            [0.0, 1.0],
            [0.39, 1.0],
            [0.52, 0.87],
            [0.52, 0.63],
            [0.39, 0.50],
            [0.0, 0.50],
        ]],
        'Q' => &[
            &[
                [0.13, 1.0],
                [0.39, 1.0],
                [0.52, 0.87],
                [0.52, 0.13],
                [0.39, 0.0],
                [0.13, 0.0],
                [0.0, 0.13],
                [0.0, 0.87],
                [0.13, 1.0],
            ],
            &[[0.26, 0.24], [0.52, -0.02]],
        ],
        'R' => &[
            &[
                [0.0, 0.0],
                [0.0, 1.0],
                [0.39, 1.0],
                [0.52, 0.87],
                [0.52, 0.65],
                [0.39, 0.52],
                [0.0, 0.52],
            ],
            &[[0.32, 0.52], [0.52, 0.0]],
        ],
        _ => &[],
    }
}

fn strokes_s_to_z(ch: char) -> Strokes {
    match ch {
        'S' => &[&[
            [0.52, 0.84],
            [0.52, 0.87],
            [0.39, 1.0],
            [0.13, 1.0],
            [0.0, 0.87],
            [0.0, 0.62],
            [0.08, 0.53],
            [0.44, 0.49],
            [0.52, 0.42],
            [0.52, 0.13],
            [0.39, 0.0],
            [0.13, 0.0],
            [0.0, 0.13],
            [0.0, 0.16],
        ]],
        'T' => &[&[[0.0, 1.0], [0.52, 1.0]], &[[0.26, 1.0], [0.26, 0.0]]],
        'U' => &[&[
            [0.0, 1.0],
            [0.0, 0.13],
            [0.13, 0.0],
            [0.39, 0.0],
            [0.52, 0.13],
            [0.52, 1.0],
        ]],
        'V' => &[&[[0.0, 1.0], [0.26, 0.0], [0.52, 1.0]]],
        'W' => &[&[
            [0.0, 1.0],
            [0.15, 0.0],
            [0.32, 0.62],
            [0.49, 0.0],
            [0.64, 1.0],
        ]],
        'X' => &[&[[0.0, 1.0], [0.52, 0.0]], &[[0.52, 1.0], [0.0, 0.0]]],
        'Y' => &[
            &[[0.0, 1.0], [0.26, 0.48], [0.52, 1.0]],
            &[[0.26, 0.48], [0.26, 0.0]],
        ],
        'Z' => &[&[[0.0, 1.0], [0.52, 1.0], [0.0, 0.0], [0.52, 0.0]]],
        _ => &[],
    }
}

fn strokes_digits_punct(ch: char) -> Strokes {
    match ch {
        '0'..='5' => strokes_digits_0_to_5(ch),
        _ => strokes_digits_6_to_9_punct(ch),
    }
}

fn strokes_digits_0_to_5(ch: char) -> Strokes {
    match ch {
        '0' => strokes_j_to_r('O'),
        '1' => &[&[[0.02, 0.80], [0.16, 1.0], [0.16, 0.0]]],
        '2' => &[&[
            [0.0, 0.82],
            [0.0, 0.87],
            [0.13, 1.0],
            [0.39, 1.0],
            [0.52, 0.87],
            [0.52, 0.56],
            [0.44, 0.46],
            [0.08, 0.24],
            [0.0, 0.14],
            [0.0, 0.0],
            [0.52, 0.0],
        ]],
        '3' => &[
            &[
                [0.0, 0.86],
                [0.13, 1.0],
                [0.39, 1.0],
                [0.52, 0.87],
                [0.52, 0.58],
                [0.42, 0.51],
                [0.21, 0.51],
            ],
            &[
                [0.42, 0.51],
                [0.52, 0.44],
                [0.52, 0.13],
                [0.39, 0.0],
                [0.13, 0.0],
                [0.0, 0.14],
            ],
        ],
        '4' => &[&[[0.38, 0.0], [0.38, 1.0], [0.0, 0.34], [0.52, 0.34]]],
        '5' => &[&[
            [0.52, 1.0],
            [0.02, 1.0],
            [0.02, 0.54],
            [0.39, 0.54],
            [0.52, 0.41],
            [0.52, 0.13],
            [0.39, 0.0],
            [0.13, 0.0],
            [0.0, 0.14],
        ]],
        _ => &[],
    }
}

fn strokes_digits_6_to_9_punct(ch: char) -> Strokes {
    match ch {
        '6' => &[&[
            [0.52, 0.88],
            [0.39, 1.0],
            [0.13, 1.0],
            [0.0, 0.87],
            [0.0, 0.13],
            [0.13, 0.0],
            [0.39, 0.0],
            [0.52, 0.13],
            [0.52, 0.46],
            [0.39, 0.54],
            [0.0, 0.54],
        ]],
        '7' => &[&[[0.0, 1.0], [0.52, 1.0], [0.18, 0.0]]],
        '8' => &[
            &[
                [0.13, 1.0],
                [0.39, 1.0],
                [0.52, 0.87],
                [0.52, 0.56],
                [0.44, 0.50],
                [0.08, 0.50],
                [0.0, 0.56],
                [0.0, 0.87],
                [0.13, 1.0],
            ],
            &[
                [0.08, 0.50],
                [0.0, 0.44],
                [0.0, 0.13],
                [0.13, 0.0],
                [0.39, 0.0],
                [0.52, 0.13],
                [0.52, 0.44],
                [0.44, 0.50],
            ],
        ],
        '9' => &[&[
            [0.0, 0.12],
            [0.13, 0.0],
            [0.39, 0.0],
            [0.52, 0.13],
            [0.52, 0.87],
            [0.39, 1.0],
            [0.13, 1.0],
            [0.0, 0.87],
            [0.0, 0.54],
            [0.13, 0.46],
            [0.52, 0.46],
        ]],
        '.' => &[&[[0.08, 0.04], [0.08, 0.10]]],
        '-' => &[&[[0.04, 0.50], [0.28, 0.50]]],
        _ => &[],
    }
}
