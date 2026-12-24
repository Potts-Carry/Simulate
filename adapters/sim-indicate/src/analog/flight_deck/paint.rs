//! Artwork in hundredths of the face radius, `x` right and `y` down from the
//! spindle.

use indicate_instrument_scene::{Anchor, FaceSlot, PaintMode::Fill, SceneError, SceneWriter};

pub(super) use super::super::law;
pub(super) use super::super::mechanics::{Drive, Gauge};
pub(super) use super::Sheet;
pub(super) use indicate_instrument_scene::Rgba8 as Ink;

pub(super) type Drawn = Result<(), SceneError>;

pub(super) const BLACK: Ink = Ink::rgb(14, 15, 16);
pub(super) const WHITE: Ink = Ink::rgb(240, 240, 232);
pub(super) const RED: Ink = Ink::rgb(206, 32, 20);
pub(super) const YELLOW: Ink = Ink::rgb(244, 200, 40);

const SCALE: f32 = super::super::SIDE as f32 * 0.005;

fn at(p: f32) -> f32 {
    (100. + p) * SCALE
}

/// The point `r` from the spindle at `deg` clockwise from twelve.
pub(super) fn polar(deg: f32, r: f32) -> [f32; 2] {
    let (s, c) = deg.to_radians().sin_cos();
    [s * r, -c * r]
}

pub(super) struct Brush<'a, 'b>(pub(super) &'a mut SceneWriter<'b>);

impl Brush<'_, '_> {
    pub(super) fn disc(&mut self, ink: Ink, [x, y]: [f32; 2], r: f32) -> Drawn {
        self.0.fill_color(ink)?;
        self.0.circle(Fill, at(x), at(y), r * SCALE)
    }

    pub(super) fn rect(&mut self, ink: Ink, [x, y]: [f32; 2], [w, h]: [f32; 2]) -> Drawn {
        self.0.fill_color(ink)?;
        self.0.rect(Fill, at(x), at(y), w * SCALE, h * SCALE)
    }

    pub(super) fn strip(&mut self, ink: Ink, [x, y]: [f32; 2], [u, v]: [f32; 2], w: f32) -> Drawn {
        self.0.stroke(ink, w * SCALE)?;
        self.0.line(at(x), at(y), at(u), at(v))
    }

    pub(super) fn fill<const N: usize>(&mut self, ink: Ink, points: [[f32; 2]; N]) -> Drawn {
        self.0.fill_color(ink)?;
        self.0.polygon(Fill, &points.map(|p| p.map(at)))
    }

    pub(super) fn tick(&mut self, ink: Ink, deg: f32, [from, to]: [f32; 2], w: f32) -> Drawn {
        self.strip(ink, polar(deg, from), polar(deg, to), w)
    }

    /// A band of width `w` centred `r` from the spindle, clockwise `from` to `to`.
    pub(super) fn band(&mut self, ink: Ink, r: f32, [from, to]: [f32; 2], w: f32) -> Drawn {
        self.0.stroke(ink, w * SCALE)?;
        self.0.arc(
            at(0.),
            at(0.),
            r * SCALE,
            (from - 90.).to_radians(),
            (to - from).to_radians(),
        )
    }

    pub(super) fn text(&mut self, ink: Ink, [x, y]: [f32; 2], height: f32, text: &str) -> Drawn {
        self.0.fill_color(ink)?;
        self.0.font(FaceSlot(1))?;
        self.0
            .text(at(x), at(y), height * SCALE, Anchor::CENTER, text)
    }

    /// The matt black ground of a painted dial.
    pub(super) fn ground(&mut self) -> Drawn {
        self.rect(BLACK, [-100., -100.], [200., 200.])
    }

    /// A hand along twelve with its hub: a blade from `tail` behind the
    /// spindle to `reach`.
    pub(super) fn hand(&mut self, reach: f32, tail: f32, w: f32) -> Drawn {
        let half = 0.5 * w;
        self.fill(
            WHITE,
            [
                [-half, tail],
                [-half, 4. - reach],
                [0., -reach],
                [half, 4. - reach],
                [half, tail],
            ],
        )?;
        self.disc(BLACK, [0., 0.], 9.)
    }

    /// `digits` in strokes, for a raised plate, which holds no lettering.
    pub(super) fn strokes(&mut self, ink: Ink, [x, y]: [f32; 2], h: f32, digits: &str) -> Drawn {
        let (step, half) = (0.78 * h, 0.5 * h);
        let mut left = x - 0.5 * step * digits.len() as f32 + 0.14 * h;
        for digit in digits.chars() {
            let mut last: Option<[f32; 2]> = None;
            for &[u, v] in stroke(digit) {
                let next = [left + 0.5 * h * u, y - half + h * v];
                if let Some(from) = last {
                    self.strip(ink, from, next, 0.16 * h)?;
                }
                last = Some(next);
            }
            left += step;
        }
        Ok(())
    }
}

/// One pen stroke in a box one wide and one high.
const fn stroke(digit: char) -> &'static [[f32; 2]] {
    match digit {
        '0' => &[[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0., 0.]],
        '1' => &[[0.5, 0.], [0.5, 1.]],
        '2' => &[[0., 0.], [1., 0.], [1., 0.5], [0., 0.5], [0., 1.], [1., 1.]],
        '3' => &[
            [0., 0.],
            [1., 0.],
            [1., 0.5],
            [0.3, 0.5],
            [1., 0.5],
            [1., 1.],
            [0., 1.],
        ],
        'P' => &[[0., 1.], [0., 0.], [1., 0.], [1., 0.5], [0., 0.5]],
        'U' => &[[0., 0.], [0., 1.], [1., 1.], [1., 0.]],
        _ => &[],
    }
}
