//! Pure-Rust analytical SDF vector rasterizer for FAA Chart Users' Guide, IAC 1, and
//! ForeFlight Aeronautical Map symbols.

/// Airport & landing facility SDF glyphs (solid/hollow, fuel ticks, beacon star, `R`/`H`/anchor).
pub mod airport;
mod airport_sdf;
/// VOR, VOR/DME, VORTAC, TACAN, DME, NDB, and NDB/DME navaid SDF glyphs.
pub mod navaid;
mod selected;
/// Reporting fixes, RNAV stars, VFR waypoints/checkpoints, CNF crosses, and planetary markers.
pub mod waypoint;

/// Straight-alpha RGBA bitmap rasterized in pure Rust for native MapLibre hosts.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderedAeroSprite {
    /// Bitmap width in pixels.
    pub width: u32,
    /// Bitmap height in pixels.
    pub height: u32,
    /// Backing density scale (`1.0..=3.0`).
    pub pixel_ratio: f32,
    /// Horizontal anchor offset in pixels (`width * 0.5`).
    pub anchor_x: f32,
    /// Vertical anchor offset in pixels (`height * 0.5`).
    pub anchor_y: f32,
    /// Straight-alpha RGBA8 pixel buffer (`width * height * 4`).
    pub rgba: Vec<u8>,
}

/// Normalized linear/sRGB color tuple `[0..1]` for analytical SDF compositing.
#[derive(Clone, Copy)]
pub(crate) struct Rgba(pub f32, pub f32, pub f32, pub f32);

/// Transparent zero-width halo so cartographic vectors render without white sticker outlines.
pub(crate) const NO_HALO: Rgba = Rgba(0.0, 0.0, 0.0, 0.0);

/// Returns `(halo_color, halo_stroke_width_pt)` — disabled (`alpha = 0`) for clean vector ink.
pub(crate) const fn halo_for(_light_chart: bool) -> (Rgba, f32) {
    (NO_HALO, 0.0)
}

/// Rasterizes any canonical FAA vector symbol spec (e.g. `"apt_h_m_f_b_r060"`, `"nav_vortac"`,
/// `"fix_wp_compulsory"`, optionally suffixed with `"_lh"` for light paper charts) at `pixel_ratio`.
///
/// `"selected:"` before the spec gives the sign of the place that the pilot has selected, and `"selected:spot"` that
/// of a place without a symbol.
#[must_use]
pub fn render_aero_sprite_rgba(symbol_spec: &str, pixel_ratio: f32) -> Option<RenderedAeroSprite> {
    let scale = pixel_ratio.clamp(1.0, 3.0);
    let spec = symbol_spec.trim();
    if let Some(symbol) = spec.strip_prefix(selected::PREFIX) {
        let symbol = selected::body(SpriteProgram::parse(symbol)?);
        let growth = selected::growth(symbol);
        let side_pt = symbol.canvas_points() * growth + 2.0 * selected::MARGIN;
        let (mut pixels, side) = rasterize(side_pt, scale, |x, y, aa, acc| {
            symbol.sample(x / growth, y / growth, aa / growth, true, acc);
        });
        selected::outline(&mut pixels, side as usize, scale);
        return Some(finish(&pixels, side, scale));
    }
    let (base_spec, light_chart) = match spec.strip_suffix("_lh") {
        Some(s) => (s, true),
        None => (spec, false),
    };
    let kind = SpriteProgram::parse(base_spec)?;
    let (pixels, side) = rasterize(kind.canvas_points(), scale, |x, y, aa, acc| {
        kind.sample(x, y, aa, light_chart, acc);
    });
    Some(finish(&pixels, side, scale))
}

/// Draws a square picture with `side_pt` points a side. Returns its pixels, with the colours multiplied by the opacity,
/// and how many there are along a side.
fn rasterize(
    side_pt: f32,
    scale: f32,
    sample: impl Fn(f32, f32, f32, &mut [f32; 4]),
) -> (Vec<[f32; 4]>, u32) {
    let dim = (side_pt * scale).round().max(16.0) as u32;
    let center = (dim as f32) * 0.5;
    let mut pixels = Vec::with_capacity((dim as usize).saturating_mul(dim as usize));
    for y in 0..dim {
        for x in 0..dim {
            let px = (x as f32 + 0.5 - center) / scale;
            let py = (y as f32 + 0.5 - center) / scale;
            let mut acc = [0.0_f32; 4];
            sample(px, py, 0.85 / scale, &mut acc);
            pixels.push(acc);
        }
    }
    (pixels, dim)
}

fn finish(pixels: &[[f32; 4]], side: u32, scale: f32) -> RenderedAeroSprite {
    let center = (side as f32) * 0.5;
    RenderedAeroSprite {
        width: side,
        height: side,
        pixel_ratio: scale,
        anchor_x: center,
        anchor_y: center,
        rgba: pixels
            .iter()
            .flat_map(|pixel| to_straight_rgba(*pixel))
            .collect(),
    }
}

#[derive(Clone, Copy)]
enum SpriteProgram {
    Airport(airport::AirportSpriteSpec),
    Navaid(navaid::NavaidSpriteSpec),
    Waypoint(waypoint::WaypointSpriteSpec),
    Spot,
}

impl SpriteProgram {
    fn parse(spec: &str) -> Option<Self> {
        if spec == "spot" {
            return Some(Self::Spot);
        }
        if let Some(a) = airport::AirportSpriteSpec::parse(spec) {
            return Some(Self::Airport(a));
        }
        if let Some(n) = navaid::NavaidSpriteSpec::parse(spec) {
            return Some(Self::Navaid(n));
        }
        waypoint::WaypointSpriteSpec::parse(spec).map(Self::Waypoint)
    }

    const fn canvas_points(self) -> f32 {
        match self {
            Self::Airport(a) => a.canvas_points(),
            Self::Navaid(n) => n.canvas_points(),
            Self::Waypoint(w) => w.canvas_points(),
            Self::Spot => selected::SPOT_CANVAS_POINTS,
        }
    }

    fn sample(self, x: f32, y: f32, aa: f32, light_chart: bool, acc: &mut [f32; 4]) {
        match self {
            Self::Airport(a) => a.sample(x, y, aa, light_chart, acc),
            Self::Navaid(n) => n.sample(x, y, aa, light_chart, acc),
            Self::Waypoint(w) => w.sample(x, y, aa, light_chart, acc),
            Self::Spot => selected::sample_spot(x, y, aa, acc),
        }
    }
}

pub(crate) fn sd_circle(x: f32, y: f32, r: f32) -> f32 {
    x.hypot(y) - r
}

pub(crate) fn sd_box(x: f32, y: f32, hx: f32, hy: f32) -> f32 {
    let dx = x.abs() - hx;
    let dy = y.abs() - hy;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

pub(crate) fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 1e-6 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (pax - bax * h).hypot(pay - bay * h)
}

pub(crate) fn blend_sdf(acc: &mut [f32; 4], sdf: f32, aa: f32, color: Rgba) {
    let t = (0.5 - sdf / aa).clamp(0.0, 1.0);
    let cov = t * t * (3.0 - 2.0 * t) * color.3;
    if cov <= 0.0 {
        return;
    }
    let inv = 1.0 - cov;
    let [ar, ag, ab, aa_acc] = *acc;
    *acc = [
        color.0 * cov + ar * inv,
        color.1 * cov + ag * inv,
        color.2 * cov + ab * inv,
        cov + aa_acc * inv,
    ];
}

fn to_straight_rgba(p: [f32; 4]) -> [u8; 4] {
    let [pr, pg, pb, pa] = p;
    let a = pa.clamp(0.0, 1.0);
    if a <= 1e-4 {
        return [0, 0, 0, 0];
    }
    let inv_a = 1.0 / a;
    [
        (pr * inv_a * 255.0).round().clamp(0.0, 255.0) as u8,
        (pg * inv_a * 255.0).round().clamp(0.0, 255.0) as u8,
        (pb * inv_a * 255.0).round().clamp(0.0, 255.0) as u8,
        (a * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}
