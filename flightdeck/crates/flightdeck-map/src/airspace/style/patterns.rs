//! Pure-Rust SDF tileable pattern bakers for FlightDeck airspace floors and side walls.

use super::{AirspaceUndersideProfile, AirspaceWallProfile};

const SQRT_3: f32 = 1.732_050_8;
const SDF_BAND: f32 = 0.25;

/// Names of all compile-time airspace SDF pattern images registered with MapLibre.
pub const ALL_AIRSPACE_PATTERN_NAMES: &[&str] = &[
    "airspace-pattern:soft-hex",
    "airspace-pattern:hex-mesh",
    "airspace-pattern:stipple-dots",
    "airspace-pattern:crosshair-ticks",
    "airspace-pattern:square-grid",
    "airspace-pattern:vertical-ribs",
    "airspace-pattern:altitude-ticks",
    "airspace-pattern:edge-band",
];

/// Straight RGBA8 or multi-channel SDF pattern raster owned by `flightdeck-map`.
#[derive(Clone, Debug, PartialEq)]
pub struct AirspacePatternImage {
    /// Registered MapLibre style image name.
    pub name: &'static str,
    /// Texture width in pixels.
    pub width: u32,
    /// Texture height in pixels.
    pub height: u32,
    /// Pixel buffer (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
    /// Layout pixel density multiplier (`1.0`).
    pub pixel_ratio: f32,
    /// True when `rgba` carries multi-channel SDF distances (`R`=stroke, `G`=accent, `B`=tone).
    pub sdf: bool,
}

fn wrap_mod(val: f32, period: f32) -> f32 {
    val - period * (val / period).floor()
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sdf_u8(dist: f32) -> u8 {
    ((1.0 - dist / SDF_BAND).clamp(0.0, 1.0) * 255.0).round() as u8
}

fn unit_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn hex_lattice_distances(u: f32, v: f32) -> (f32, f32) {
    let px = u;
    let py = v * SQRT_3;
    let hx = 0.5_f32;
    let hy = 0.5_f32 * SQRT_3;
    let ax = wrap_mod(px, 1.0) - hx;
    let ay = wrap_mod(py, SQRT_3) - hy;
    let bx = wrap_mod(px - hx, 1.0) - hx;
    let by = wrap_mod(py - hy, SQRT_3) - hy;
    let (gx, gy) = if ax * ax + ay * ay < bx * bx + by * by {
        (ax, ay)
    } else {
        (bx, by)
    };
    let apx = gx.abs();
    let apy = gy.abs();
    let hex_dist = (0.5 - (apx * 0.5 + apy * 0.866_025_4).max(apx)).max(0.0);
    let dot_dist = gx.hypot(gy);
    (hex_dist, dot_dist)
}

fn bake_tile(
    name: &'static str,
    width: u32,
    height: u32,
    pixel_fn: impl Fn(f32, f32) -> [u8; 4],
) -> AirspacePatternImage {
    let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height {
        let v = (y as f32 + 0.5) / height as f32;
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            rgba.extend_from_slice(&pixel_fn(u, v));
        }
    }
    AirspacePatternImage {
        name,
        width,
        height,
        rgba,
        pixel_ratio: 1.0,
        sdf: true,
    }
}

/// Renders one named airspace pattern texture (`"airspace-pattern:..."`), or `None` if unknown.
#[must_use]
pub fn render_airspace_pattern_image(name: &str) -> Option<AirspacePatternImage> {
    match name {
        "airspace-pattern:soft-hex" => {
            Some(bake_tile("airspace-pattern:soft-hex", 256, 444, |u, v| {
                let (hex_dist, dot_dist) = hex_lattice_distances(u, v);
                [sdf_u8(hex_dist), sdf_u8(dot_dist), 0, 255]
            }))
        }
        "airspace-pattern:hex-mesh" => {
            Some(bake_tile("airspace-pattern:hex-mesh", 256, 444, |u, v| {
                let (hex_dist, _) = hex_lattice_distances(u, v);
                [sdf_u8(hex_dist), 0, 0, 255]
            }))
        }
        "airspace-pattern:stipple-dots" => Some(bake_tile(
            "airspace-pattern:stipple-dots",
            256,
            444,
            |u, v| {
                let (_, dot_dist) = hex_lattice_distances(u, v);
                [0, sdf_u8(dot_dist), 0, 255]
            },
        )),
        "airspace-pattern:crosshair-ticks" => Some(bake_tile(
            "airspace-pattern:crosshair-ticks",
            128,
            128,
            |u, v| {
                let dx = (u - 0.5).abs();
                let dy = (v - 0.5).abs();
                let arm = 0.085_f32;
                let dist_h = (dx - arm).max(0.0).hypot(dy);
                let dist_v = dx.hypot((dy - arm).max(0.0));
                [sdf_u8(dist_h.min(dist_v)), 0, 0, 255]
            },
        )),
        "airspace-pattern:square-grid" => Some(bake_tile(
            "airspace-pattern:square-grid",
            128,
            128,
            |u, v| {
                let dist = u.min(1.0 - u).min(v.min(1.0 - v));
                [sdf_u8(dist), 0, 0, 255]
            },
        )),
        "airspace-pattern:vertical-ribs" => Some(bake_tile(
            "airspace-pattern:vertical-ribs",
            128,
            128,
            |u, v| {
                let dist = (u - 0.5).abs();
                let rim = (2.0 * v - 1.0).abs();
                [sdf_u8(dist), 0, unit_u8(0.48 * rim * rim * rim), 255]
            },
        )),
        "airspace-pattern:altitude-ticks" => Some(bake_tile(
            "airspace-pattern:altitude-ticks",
            64,
            256,
            |_u, v| {
                let dist_major = v.min(1.0 - v);
                let minor = (1.0 - smoothstep(0.0, 0.014, (v - 0.5).abs())) * 0.55;
                [sdf_u8(dist_major), 0, unit_u8(minor), 255]
            },
        )),
        "airspace-pattern:edge-band" => {
            Some(bake_tile("airspace-pattern:edge-band", 64, 128, |_u, v| {
                let prox = 1.0 - smoothstep(0.0, 0.14, v.min(1.0 - v));
                [0, 0, unit_u8(prox * prox), 255]
            }))
        }
        _ => None,
    }
}

/// Renders the deduplicated pattern images needed by `(underside, wall)`.
#[must_use]
pub fn required_airspace_pattern_images(
    underside: AirspaceUndersideProfile,
    wall: AirspaceWallProfile,
) -> Vec<AirspacePatternImage> {
    let mut names = Vec::new();
    if let Some(spec) = underside.pattern_spec() {
        names.push(spec.image);
    }
    if let Some(spec) = wall.pattern_spec()
        && !names.contains(&spec.image)
    {
        names.push(spec.image);
    }
    names
        .into_iter()
        .filter_map(render_airspace_pattern_image)
        .collect()
}

/// Renders all airspace pattern images used by [`AirspaceUndersideProfile::DEFAULT`] and
/// [`AirspaceWallProfile::DEFAULT`].
#[must_use]
pub fn default_airspace_pattern_images() -> Vec<AirspacePatternImage> {
    required_airspace_pattern_images(
        AirspaceUndersideProfile::DEFAULT,
        AirspaceWallProfile::DEFAULT,
    )
}
