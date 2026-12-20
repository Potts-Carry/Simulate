use core::f64::consts::PI;

use world_core::GeodeticPosition;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ExtrudePart {
    Full,
    Walls,
    Floor,
    Roof,
}

#[derive(Clone, Copy)]
pub(super) struct TileSeamBounds {
    pub(super) west_lon: f64,
    pub(super) south_lat: f64,
    pub(super) east_lon: f64,
    pub(super) north_lat: f64,
}

pub(super) fn parse_mvt_sector_tag(sector: Option<&str>) -> (ExtrudePart, Option<TileSeamBounds>) {
    let Some(raw) = sector else {
        return (ExtrudePart::Full, None);
    };
    let mut it = raw.split(':');
    if it.next() != Some("mvt") {
        return (ExtrudePart::Full, None);
    }
    let part = match it.next() {
        Some("walls") => ExtrudePart::Walls,
        Some("floor") => ExtrudePart::Floor,
        Some("roof") => ExtrudePart::Roof,
        _ => ExtrudePart::Full,
    };
    let seam = match (
        it.next().and_then(|s| s.parse::<u8>().ok()),
        it.next().and_then(|s| s.parse::<u32>().ok()),
        it.next().and_then(|s| s.parse::<u32>().ok()),
    ) {
        (Some(z), Some(tx), Some(ty)) => Some(tile_seam_bounds(z, tx, ty)),
        _ => None,
    };
    (part, seam)
}

fn tile_seam_bounds(zoom: u8, tile_x: u32, tile_y: u32) -> TileSeamBounds {
    let n = f64::from(1u32 << zoom.min(24));
    let lon_of = |x: u32| (f64::from(x) / n) * 360.0 - 180.0;
    let lat_of = |y: u32| {
        let v = f64::from(y) / n;
        libm::atan(libm::sinh(PI * (1.0 - 2.0 * v))).to_degrees()
    };
    TileSeamBounds {
        west_lon: lon_of(tile_x),
        east_lon: lon_of(tile_x.saturating_add(1)),
        north_lat: lat_of(tile_y),
        south_lat: lat_of(tile_y.saturating_add(1)),
    }
}

pub(super) fn is_on_tile_seam(a: GeodeticPosition, b: GeodeticPosition, s: TileSeamBounds) -> bool {
    let tol = 2.0e-5;
    let on_west =
        (a.longitude_deg - s.west_lon).abs() <= tol && (b.longitude_deg - s.west_lon).abs() <= tol;
    let on_east =
        (a.longitude_deg - s.east_lon).abs() <= tol && (b.longitude_deg - s.east_lon).abs() <= tol;
    let on_north =
        (a.latitude_deg - s.north_lat).abs() <= tol && (b.latitude_deg - s.north_lat).abs() <= tol;
    let on_south =
        (a.latitude_deg - s.south_lat).abs() <= tol && (b.latitude_deg - s.south_lat).abs() <= tol;
    on_west || on_east || on_north || on_south
}
