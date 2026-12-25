//! Draws the page. Everything here is given in millimetres of the page and comes out in
//! pixels.

mod chrome;
mod controls;
mod guards;
mod indicators;
mod lists;

use sim_aircraft_systems::LampColour;

use crate::drawing::{Align, Rect, Rgba8, Shape, Sheet, Stroke, Text};
use crate::layout::{Name, SMALL};
use crate::lettering::cut;
use crate::scale::Scale;

pub(crate) use chrome::{Chrome, chrome, more, tabs};
pub(crate) use controls::{Marked, control};
pub(crate) use indicators::indicator;
pub(crate) use lists::{pane, rows};

/// Behind everything. A little of the view shows through.
pub(crate) const GROUND: Rgba8 = Rgba8::rgba(10, 14, 18, 244);
/// A bar or a pane.
pub(crate) const PANE: Rgba8 = Rgba8::rgb(20, 26, 32);
/// The plate of one control.
pub(crate) const PLATE: Rgba8 = Rgba8::rgb(33, 40, 48);
/// What moves, and what can be pushed.
pub(crate) const PART: Rgba8 = Rgba8::rgb(62, 73, 85);
/// The hollow a part moves in.
pub(crate) const HOLLOW: Rgba8 = Rgba8::rgb(13, 17, 22);
/// An edge between two of these.
pub(crate) const EDGE: Rgba8 = Rgba8::rgb(84, 97, 110);
/// What is to be read.
pub(crate) const BRIGHT: Rgba8 = Rgba8::rgb(238, 242, 245);
/// What is beside it.
pub(crate) const DIM: Rgba8 = Rgba8::rgb(158, 171, 183);
/// Metal: a bat, a pointer, the head of a breaker.
pub(crate) const METAL: Rgba8 = Rgba8::rgb(205, 212, 218);
/// The control the checklist points at.
pub(crate) const POINTED: Rgba8 = Rgba8::rgb(64, 208, 255);
/// A guard.
pub(crate) const GUARD: Rgba8 = Rgba8::rgb(214, 66, 56);
/// What was refused, and what is assumed.
pub(crate) const CAUTION: Rgba8 = Rgba8::rgb(255, 184, 64);
/// What is done.
pub(crate) const DONE: Rgba8 = Rgba8::rgb(96, 220, 128);

/// The width of a thin and of a thick line, millimetres.
pub(crate) const THIN: f32 = 0.2;
pub(crate) const THICK: f32 = 0.6;

/// The colour of a lit lamp.
pub(crate) fn lamp_colour(colour: LampColour) -> Rgba8 {
    match colour {
        LampColour::Red => Rgba8::rgb(255, 76, 64),
        LampColour::Amber => Rgba8::rgb(255, 184, 48),
        LampColour::Green => Rgba8::rgb(72, 224, 112),
        LampColour::White => Rgba8::rgb(250, 250, 240),
        LampColour::Blue => Rgba8::rgb(96, 176, 255),
    }
}

/// `share` of `one` with the rest of `other`, opaque.
pub(crate) fn mixed(one: Rgba8, other: Rgba8, share: f32) -> Rgba8 {
    let mix = |a: u8, b: u8| {
        let value = f32::from(a) * share + f32::from(b) * (1.0 - share);
        value.round().clamp(0.0, 255.0) as u8
    };
    Rgba8::rgb(
        mix(one.r, other.r),
        mix(one.g, other.g),
        mix(one.b, other.b),
    )
}

/// Draws on one sheet of the page.
pub(crate) struct Pen {
    scale: Scale,
    /// Where the origin of what is drawn lies on the page, millimetres.
    origin: [f32; 2],
    clip: Rect,
    shapes: Vec<Shape>,
}

impl Pen {
    /// A pen for what is seen of the page through `clip`.
    pub(crate) fn new(scale: Scale, clip: Rect) -> Self {
        Self {
            scale,
            origin: [0.0; 2],
            clip,
            shapes: Vec::new(),
        }
    }

    /// Puts the origin of what is drawn from now on to `origin` on the page.
    pub(crate) fn from(&mut self, origin: [f32; 2]) {
        self.origin = origin;
    }

    /// Whether anything of `rect` is seen.
    pub(crate) fn sees(&self, rect: Rect) -> bool {
        let [x, y] = self.origin;
        rect.moved(x, y).meets(&self.clip)
    }

    /// The sheet drawn.
    pub(crate) fn done(self) -> Sheet {
        let clip = snapped(self.scale, self.clip);
        Sheet {
            clip,
            shapes: self.shapes,
        }
    }

    fn at(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [left, top] = self.origin;
        [self.scale.px(x + left), self.scale.px(y + top)]
    }

    fn stroke(&self, colour: Rgba8, width: f32) -> Stroke {
        Stroke {
            colour,
            width: self.scale.px(width).max(1.0),
        }
    }

    pub(crate) fn boxed(&mut self, rect: Rect, fill: Option<Rgba8>, edge: Option<(Rgba8, f32)>) {
        let [x, y] = self.origin;
        self.shapes.push(Shape::Box {
            rect: snapped(self.scale, rect.moved(x, y)),
            fill,
            edge: edge.map(|(colour, width)| self.stroke(colour, width)),
        });
    }

    pub(crate) fn disc(
        &mut self,
        centre: [f32; 2],
        radius: f32,
        fill: Option<Rgba8>,
        edge: Option<(Rgba8, f32)>,
    ) {
        self.shapes.push(Shape::Disc {
            centre: self.at(centre),
            radius: self.scale.px(radius),
            fill,
            edge: edge.map(|(colour, width)| self.stroke(colour, width)),
        });
    }

    pub(crate) fn area(&mut self, corners: &[[f32; 2]], fill: Rgba8) {
        self.shapes.push(Shape::Area {
            corners: corners.iter().map(|corner| self.at(*corner)).collect(),
            fill,
        });
    }

    pub(crate) fn path(&mut self, points: &[[f32; 2]], colour: Rgba8, width: f32) {
        self.shapes.push(Shape::Path {
            points: points.iter().map(|point| self.at(*point)).collect(),
            stroke: self.stroke(colour, width),
        });
    }

    pub(crate) fn bow(
        &mut self,
        (centre, radius): ([f32; 2], f32),
        (start, sweep): (f32, f32),
        colour: Rgba8,
        width: f32,
    ) {
        self.shapes.push(Shape::Bow {
            centre: self.at(centre),
            radius: self.scale.px(radius),
            start,
            sweep,
            stroke: self.stroke(colour, width),
        });
    }

    pub(crate) fn text(
        &mut self,
        at: [f32; 2],
        size: f32,
        align: Align,
        colour: Rgba8,
        text: impl Into<String>,
    ) {
        self.shapes.push(Shape::Text(Text {
            at: self.at(at),
            size: self.scale.px(size),
            align,
            colour,
            text: text.into(),
        }));
    }

    /// `text` in one line of `rect`, cut where it is wider.
    pub(crate) fn line_in(
        &mut self,
        rect: Rect,
        size: f32,
        align: Align,
        colour: Rgba8,
        text: &str,
    ) {
        let [middle, height] = rect.centre();
        let x = match align {
            Align::Left => rect.x,
            Align::Centre => middle,
            Align::Right => rect.right(),
        };
        let most = crate::lettering::letters_in(rect.w, size);
        self.text([x, height], size, align, colour, cut(text, most));
    }

    /// Lines of `pitch` under one another, their block in the middle of `rect`.
    pub(crate) fn block(
        &mut self,
        rect: Rect,
        lines: &[String],
        (size, pitch): (f32, f32),
        align: Align,
        colour: Rgba8,
    ) {
        let [middle, height] = rect.centre();
        let x = match align {
            Align::Left => rect.x,
            Align::Centre => middle,
            Align::Right => rect.right(),
        };
        let mut y = height - pitch * (lines.len() as f32 - 1.0) / 2.0;
        for line in lines {
            self.text([x, y], size, align, colour, line.as_str());
            y += pitch;
        }
    }

    /// A lamp in `name`'s rectangle: lit, a tile of its colour with dark letters; dark, its
    /// colour in the letters and the edge alone.
    pub(crate) fn lamp(&mut self, name: &Name, colour: LampColour, lit: bool, size: f32) {
        let bright = lamp_colour(colour);
        let (fill, edge, letters) = if lit {
            (bright, bright, HOLLOW)
        } else {
            (
                HOLLOW,
                mixed(bright, HOLLOW, 0.4),
                mixed(bright, HOLLOW, 0.55),
            )
        };
        self.boxed(name.rect, Some(fill), Some((edge, THIN)));
        self.block(
            name.rect,
            &name.lines,
            (size, size * 1.5),
            Align::Centre,
            letters,
        );
    }

    /// A key of the page itself.
    pub(crate) fn key(&mut self, rect: Rect, text: &str, colour: Rgba8) {
        self.boxed(rect, Some(PART), Some((EDGE, THIN)));
        self.line_in(rect.inset(0.8), SMALL, Align::Centre, colour, text);
    }
}

/// `rect` in pixels with its edges on whole ones, so that they are drawn sharp.
fn snapped(scale: Scale, rect: Rect) -> Rect {
    let [left, top] = [scale.px(rect.x).round(), scale.px(rect.y).round()];
    let [right, bottom] = [
        scale.px(rect.right()).round(),
        scale.px(rect.bottom()).round(),
    ];
    Rect::new(left, top, right - left, bottom - top)
}
