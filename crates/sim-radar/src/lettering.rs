//! Lines, circles and stroked capitals in a screen's one ink.

/// Where a line of text sits about its anchor point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anchor {
    Start,
    Middle,
    End,
}

/// Cells of a glyph across, up and to the next glyph.
const GLYPH_WIDTH: f64 = 4.0;
const GLYPH_HEIGHT: f64 = 6.0;
const GLYPH_ADVANCE: f64 = 5.6;

/// Draws in units of half the picture's side from its middle, `y` down, and
/// records how much ink covers each pixel.
pub(crate) struct Pen {
    size_px: u32,
    cover: Vec<u8>,
}

impl Pen {
    pub(crate) fn on_square(size_px: u32) -> Self {
        Self {
            size_px,
            cover: vec![0; size_px as usize * size_px as usize],
        }
    }

    /// Goes on inking a square picture that `cover` already lies on.
    pub(crate) fn over(size_px: u32, cover: Vec<u8>) -> Self {
        Self { size_px, cover }
    }

    pub(crate) fn into_cover(self) -> Vec<u8> {
        self.cover
    }

    /// Inks the box around `low..high` where `distance` to the shape's middle
    /// line is under half of `width`, feathered over one pixel.
    fn stroke(
        &mut self,
        (low, high): ([f64; 2], [f64; 2]),
        width: f64,
        strength: f64,
        distance: impl Fn(f64, f64) -> f64,
    ) {
        let half = f64::from(self.size_px) * 0.5;
        let reach = 0.5 * width + 1.0 / half;
        let to_px = |v: f64| ((v + 1.0) * half).clamp(0.0, f64::from(self.size_px));
        let columns =
            to_px(low[0] - reach).floor() as usize..to_px(high[0] + reach).ceil() as usize;
        let rows = to_px(low[1] - reach).floor() as usize..to_px(high[1] + reach).ceil() as usize;
        let lines = self.cover.chunks_exact_mut(self.size_px as usize);
        for (row, line) in lines.enumerate().skip(rows.start).take(rows.len()) {
            let y = (row as f64 + 0.5) / half - 1.0;
            let pixels = line.iter_mut().enumerate();
            for (column, pixel) in pixels.skip(columns.start).take(columns.len()) {
                let x = (column as f64 + 0.5) / half - 1.0;
                let inside_px = (0.5 * width - distance(x, y)) * half + 0.5;
                let cover = (inside_px.clamp(0.0, 1.0) * strength * 255.0) as u8;
                *pixel = (*pixel).max(cover);
            }
        }
    }

    pub(crate) fn circle(&mut self, radius: f64, width: f64, strength: f64) {
        let bounds = ([-radius; 2], [radius; 2]);
        self.stroke(bounds, width, strength, |x, y| {
            (libm::hypot(x, y) - radius).abs()
        });
    }

    pub(crate) fn line(&mut self, from: [f64; 2], to: [f64; 2], width: f64, strength: f64) {
        let [ax, ay] = from;
        let [bx, by] = to;
        let (dx, dy) = (bx - ax, by - ay);
        let square = (dx * dx + dy * dy).max(1.0e-12);
        let bounds = ([ax.min(bx), ay.min(by)], [ax.max(bx), ay.max(by)]);
        self.stroke(bounds, width, strength, |x, y| {
            let t = (((x - ax) * dx + (y - ay) * dy) / square).clamp(0.0, 1.0);
            libm::hypot(x - ax - t * dx, y - ay - t * dy)
        });
    }

    /// Letters `text` with capitals `height` high, centred on `at` upright.
    pub(crate) fn text(&mut self, text: &str, at: [f64; 2], height: f64, anchor: Anchor) {
        let cell = height / GLYPH_HEIGHT;
        let count = text.chars().count() as f64;
        let width = (count * GLYPH_ADVANCE - (GLYPH_ADVANCE - GLYPH_WIDTH)).max(0.0) * cell;
        let [x, y] = at;
        let mut left = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - 0.5 * width,
            Anchor::End => x - width,
        };
        let top = y - 0.5 * height;
        for letter in text.chars() {
            for path in strokes(letter.to_ascii_uppercase()).split(' ') {
                self.path(path, [left, top], cell);
            }
            left += GLYPH_ADVANCE * cell;
        }
    }

    /// Draws a run of `xy` digit pairs, each a point of the glyph's grid.
    fn path(&mut self, path: &str, [left, top]: [f64; 2], cell: f64) {
        let mut digits = path
            .bytes()
            .map(|digit| f64::from(digit.wrapping_sub(b'0')));
        let mut from: Option<[f64; 2]> = None;
        while let (Some(x), Some(y)) = (digits.next(), digits.next()) {
            let to = [left + x * cell, top + y * cell];
            self.line(from.unwrap_or(to), to, 0.95 * cell, 1.0);
            from = Some(to);
        }
    }
}

/// Strokes of a glyph on a grid 4 across and 6 down, as runs of `xy` pairs.
/// Anything without a shape here is a space.
fn strokes(letter: char) -> &'static str {
    match letter {
        'A' => "0602204246 0444",
        'B' => "0006364544330300 0030414233",
        'C' => "4130100105163645",
        'D' => "00062645412000",
        'E' => "40000646 0333",
        'F' => "400006 0333",
        'G' => "41301001051636454323",
        'H' => "0006 4046 0343",
        'I' => "1030 2026 1636",
        'J' => "404536160504",
        'K' => "0006 4003 1346",
        'L' => "000646",
        'M' => "0600234046",
        'N' => "06004640",
        'O' => "100105163645413010",
        'P' => "060030414233 0333",
        'Q' => "100105163645413010 2446",
        'R' => "060030414233 0333 2346",
        'S' => "413010010213334445361605",
        'T' => "0040 2026",
        'U' => "000516364540",
        'V' => "002640",
        'W' => "0016233640",
        'X' => "0046 4006",
        'Y' => "002340 2326",
        'Z' => "00400646",
        '0' => "100105163645413010",
        '1' => "112026 1636",
        '2' => "01103041420646",
        '3' => "0110304142334445361605 1333",
        '4' => "36300444",
        '5' => "40000232434445361605",
        '6' => "413010010516364544331304",
        '7' => "004016",
        '8' => "13334445361605041302011030414233",
        '9' => "433313020110304145361605",
        '-' => "1333",
        '+' => "0343 2125",
        '.' => "2626",
        '/' => "0640",
        _ => "",
    }
}

/// `over` laid on `under` where ink covers the pixel by `cover` of 255.
pub(crate) fn blend(under: [u8; 3], over: [u8; 3], cover: u8) -> [u8; 3] {
    let cover = u32::from(cover);
    let mut mixed = under;
    for (channel, top) in mixed.iter_mut().zip(over) {
        let sum = u32::from(*channel) * (255 - cover) + u32::from(top) * cover;
        *channel = (sum / 255).min(255) as u8;
    }
    mixed
}
