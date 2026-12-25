//! The picture of the page, in plain shapes and texts.

mod scenes;

pub use indicate_instrument_scene::Rgba8;
use indicate_instrument_scene::nominal_text_ink_width;

/// An upright rectangle, in pixels from the top left corner of the surface.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width.
    pub w: f32,
    /// The height.
    pub h: f32,
}

impl Rect {
    /// The rectangle with its corner at `(x, y)`, `w` wide and `h` high.
    #[must_use]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// The right edge.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    /// The bottom edge.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// The middle.
    #[must_use]
    pub fn centre(&self) -> [f32; 2] {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }

    /// Whether `at` lies in it. Of two rectangles side by side, one has the edge.
    #[must_use]
    pub fn contains(&self, at: [f32; 2]) -> bool {
        let [x, y] = at;
        self.x <= x && x < self.right() && self.y <= y && y < self.bottom()
    }

    /// Whether the two have more than an edge in common.
    #[must_use]
    pub fn meets(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// The same, moved.
    #[must_use]
    pub fn moved(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    /// The same with every edge moved inwards by `by`, or outwards by a negative one; never
    /// less than nothing.
    #[must_use]
    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            (self.w - 2.0 * by).max(0.0),
            (self.h - 2.0 * by).max(0.0),
        )
    }
}

/// How a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    /// Its colour.
    pub colour: Rgba8,
    /// Its width, pixels.
    pub width: f32,
}

/// Which part of a text stands at its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// Its left end.
    Left,
    /// Its middle.
    Centre,
    /// Its right end.
    Right,
}

/// One text. It stands on its place with the middle of its height.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// Its place, pixels.
    pub at: [f32; 2],
    /// The height of its capitals, pixels.
    pub size: f32,
    /// Which part of it stands at its place.
    pub align: Align,
    /// Its colour.
    pub colour: Rgba8,
    /// What is written, in letters the page's lettering has.
    pub text: String,
}

impl Text {
    /// The rectangle its letters lie in.
    #[must_use]
    pub fn extent(&self) -> Rect {
        let width = nominal_text_ink_width(self.size, self.text.chars().count());
        let [x, y] = self.at;
        let left = match self.align {
            Align::Left => x,
            Align::Centre => x - width / 2.0,
            Align::Right => x - width,
        };
        Rect::new(left, y - self.size / 2.0, width, self.size)
    }
}

/// One shape of the picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A rectangle.
    Box {
        /// Where.
        rect: Rect,
        /// What it is filled with.
        fill: Option<Rgba8>,
        /// Its edge.
        edge: Option<Stroke>,
    },
    /// A circle.
    Disc {
        /// Its centre.
        centre: [f32; 2],
        /// Its radius.
        radius: f32,
        /// What it is filled with.
        fill: Option<Rgba8>,
        /// Its edge.
        edge: Option<Stroke>,
    },
    /// A filled area with straight edges.
    Area {
        /// Its corners in order.
        corners: Vec<[f32; 2]>,
        /// What it is filled with.
        fill: Rgba8,
    },
    /// A line from point to point.
    Path {
        /// The points.
        points: Vec<[f32; 2]>,
        /// How it is drawn.
        stroke: Stroke,
    },
    /// A part of a circle's edge.
    Bow {
        /// The centre of the circle.
        centre: [f32; 2],
        /// Its radius.
        radius: f32,
        /// Where the bow begins, radians clockwise from the right.
        start: f32,
        /// How far it goes on clockwise, radians.
        sweep: f32,
        /// How it is drawn.
        stroke: Stroke,
    },
    /// A text.
    Text(Text),
}

/// Shapes that are drawn in order and cut off at one rectangle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    /// Nothing of the sheet is seen outside of it.
    pub clip: Rect,
    /// The shapes, each over the ones before it.
    pub shapes: Vec<Shape>,
}

/// The picture of the page: sheets, each over the ones before it.
///
/// [`scenes`](Self::scenes) writes it for the simulator's own drawing of flat things.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drawing {
    /// Width and height of the surface, pixels.
    pub size: [f32; 2],
    /// The sheets.
    pub sheets: Vec<Sheet>,
}

impl Drawing {
    /// Every text of the picture with the rectangle it is cut off at.
    pub fn texts(&self) -> impl Iterator<Item = (&Text, Rect)> {
        self.sheets.iter().flat_map(|sheet| {
            sheet.shapes.iter().filter_map(|shape| match shape {
                Shape::Text(text) => Some((text, sheet.clip)),
                _ => None,
            })
        })
    }

    /// Whether `words` are written somewhere, as one text or a part of one.
    #[must_use]
    pub fn says(&self, words: &str) -> bool {
        self.texts().any(|(text, _)| text.text.contains(words))
    }
}
