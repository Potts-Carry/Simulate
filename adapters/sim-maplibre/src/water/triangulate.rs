//! Polygon-with-holes triangulation, `[0, extent]` box clipping, globe subdivision, and `64×64` mask.

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use maplibre::projection::body::Body;
use sim_geo::Geodetic;

use crate::pose::{sphere_enu_basis, unit_sphere_from_geodetic};

use super::mask::{clear_bridge_mask_64x64, rasterize_mask_64x64};
use super::mvt::{DecodedMvtWater, WaterPolygon};

mod bridges;
mod shore;
mod spray;

pub(super) use shore::Shore;
use shore::clip_triangle_to_unit_box;

/// Maximum midpoint subdivision depth to follow globe curvature at z13.
pub(super) const MAX_SUBDIV_DEPTH: u8 = 3;

/// Single GPU vertex for water cutout and surface passes (tile-local ENU metres + shoreline distance).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct WaterVertex {
    pub(crate) position: [f32; 3],
    pub(crate) shore_dist_m: f32,
}

/// One surface elevation per lake or river polygon. All sea polygons share a plane.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WaterPatch {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) inland_sample: Option<Geodetic>,
}

/// Tile-local endpoints of a real shoreline. The fourth component
/// selects the channel (ocean, inland, sand or built-up waterfront).
pub(super) type ShoreSegment = [[f32; 4]; 2];

/// Decoded, triangulated, clipped tile mesh + bridge deck exclusion mesh + CPU `64×64` bitmask.
#[derive(Clone, Debug)]
pub(crate) struct DecodedWaterTile {
    pub(crate) anchor_geo: Geodetic,
    pub(crate) patches: Vec<WaterPatch>,
    pub(crate) vertices: Vec<WaterVertex>,
    pub(crate) indices: Vec<u32>,
    pub(crate) bridge_vertices: Vec<WaterVertex>,
    pub(crate) bridge_indices: Vec<u32>,
    pub(crate) mask_64: [u64; 64],
    pub(super) surfaces: Box<[u16]>,
    pub(super) shoreline: Vec<ShoreSegment>,
    /// Tile-local position and seaward bearing in radians, at intervals along the marine edge.
    pub(super) spray: Vec<[f32; 4]>,
}

/// Converts Web Mercator tile `(zoom, x, y)` + normalized `(u, v) ∈ [0, 1]^2` into `Geodetic` at `0 m` MSL.
pub(crate) fn tile_uv_to_geodetic(zoom: u8, x: u32, y: u32, u: f64, v: f64) -> Geodetic {
    let n = f64::from(1_u32 << zoom.min(30));
    let lon_deg = ((f64::from(x) + u) / n) * 360.0 - 180.0;
    let y_norm = ((f64::from(y) + v) / n).clamp(1e-7, 1.0 - 1e-7);
    let lat_rad = (std::f64::consts::PI * (1.0 - 2.0 * y_norm)).sinh().atan();
    Geodetic {
        lat_rad,
        lon_rad: lon_deg.to_radians(),
        height_m: 0.0,
    }
}

/// Triangulates `polygons` & `bridges`, clips strictly to `[0, 1]^2`, subdivides for Earth
/// curvature, projects to tile-local ENU (`WaterVertex`), and builds the `64×64` water bitmask.
pub(crate) fn build_water_tile_mesh(
    zoom: u8,
    x: u32,
    y: u32,
    tile: &DecodedMvtWater,
    radius_meters: f64,
) -> Option<DecodedWaterTile> {
    let anchor_geo = tile_uv_to_geodetic(zoom, x, y, 0.5, 0.5);
    let tile_m = std::f64::consts::TAU * radius_meters * anchor_geo.lat_rad.cos()
        / f64::from(1_u32 << zoom.min(30));
    let polygons = tile.polygons.as_slice();
    let shore = Shore::new(tile_m, polygons);
    let mut subdivided_uv = Vec::new();
    let patches = triangulate_patches(zoom, x, y, polygons, &shore, &mut subdivided_uv)?;
    let (mut mask_64, surfaces) = rasterize_mask_64x64(&subdivided_uv, &patches);
    if subdivided_uv.is_empty() {
        return None;
    }

    let (vertices, indices) = project_subdivided_triangles(
        zoom,
        x,
        y,
        anchor_geo,
        &subdivided_uv,
        &shore,
        radius_meters,
    );
    if indices.is_empty() {
        return None;
    }

    let (bridge_uv, bridge_vertices, bridge_indices) =
        bridges::build_bridge_mesh(zoom, x, y, anchor_geo, &tile.bridges, radius_meters);
    clear_bridge_mask_64x64(&mut mask_64, &bridge_uv);

    let basis = sphere_enu_basis(anchor_geo.lat_deg(), anchor_geo.lon_deg());
    let center = unit_sphere_from_geodetic(&anchor_geo) * radius_meters;
    let (shoreline, spray) = project_shoreline(tile, tile_m, |p| {
        project_uv(zoom, x, y, p, radius_meters, center, basis)
    });
    Some(DecodedWaterTile {
        shoreline,
        spray,
        anchor_geo,
        patches,
        vertices,
        indices,
        bridge_vertices,
        bridge_indices,
        mask_64,
        surfaces,
    })
}

fn project_shoreline(
    tile: &DecodedMvtWater,
    tile_m: f64,
    project: impl Fn([f64; 2]) -> [f32; 3],
) -> (Vec<ShoreSegment>, Vec<[f32; 4]>) {
    let mut coast = Vec::new();
    let mut segments = Vec::new();
    let mut raw = Vec::new();
    let mut contour = |ring: &[[f64; 2]], extent: f64, channel: f32| {
        shore::collect_ring_segments(ring, extent.max(1.0).recip(), &mut raw);
        if channel == 0.0 {
            coast.extend_from_slice(&raw);
        }
        segments.extend(raw.drain(..).map(|line| {
            line.map(|p| {
                let [e, n, u] = project(p);
                [e, n, u, channel]
            })
        }));
    };
    for polygon in &tile.polygons {
        for ring in std::iter::once(&polygon.exterior).chain(&polygon.holes) {
            contour(ring, polygon.extent, if polygon.ocean { 0.0 } else { 1.0 });
        }
    }
    if tile.polygons.iter().any(|p| p.ocean) {
        for (areas, channel) in [(&tile.sand, 2.0), (&tile.ports, 3.0)] {
            for area in areas {
                for ring in &area.rings {
                    contour(ring, area.extent, channel);
                }
            }
        }
    }
    (segments, spray::sources(&coast, tile_m, project))
}

fn triangulate_patches(
    zoom: u8,
    x: u32,
    y: u32,
    polygons: &[WaterPolygon],
    shore: &Shore,
    subdivided_uv: &mut Vec<[[f64; 2]; 3]>,
) -> Option<Vec<WaterPatch>> {
    let mut patches: Vec<WaterPatch> = Vec::new();
    let mut curved = Vec::new();
    let mut triangles = Vec::new();
    let ordered = polygons
        .iter()
        .filter(|p| p.ocean)
        .chain(polygons.iter().filter(|p| !p.ocean));
    for poly in ordered {
        triangles.clear();
        triangulate_and_clip_polygon(poly, &mut triangles);
        if triangles.is_empty() {
            continue;
        }
        let start = u32::try_from(subdivided_uv.len().checked_mul(3)?).ok()?;
        for &tri in &triangles {
            curved.clear();
            subdivide_tri_uv(tri, 0.25, MAX_SUBDIV_DEPTH, &mut curved);
            for &face in &curved {
                shore.refine(face, subdivided_uv);
            }
        }
        let end = u32::try_from(subdivided_uv.len().checked_mul(3)?).ok()?;
        if poly.ocean
            && let Some(sea) = patches.first_mut()
        {
            sea.end = end;
            continue;
        }
        let inland_sample = if poly.ocean {
            None
        } else {
            sample_interior_geo(zoom, x, y, &triangles)
        };
        patches.push(WaterPatch {
            start,
            end,
            inland_sample,
        });
    }
    Some(patches)
}

fn sample_interior_geo(
    zoom: u8,
    x: u32,
    y: u32,
    subdivided_uv: &[[[f64; 2]; 3]],
) -> Option<Geodetic> {
    let &[a, b, c] = subdivided_uv
        .iter()
        .max_by(|&[a0, b0, c0], &[a1, b1, c1]| {
            let area0 = cross2(*a0, *b0, *c0).abs();
            let area1 = cross2(*a1, *b1, *c1).abs();
            area0.total_cmp(&area1)
        })?;
    let cu = (a[0] + b[0] + c[0]) / 3.0;
    let cv = (a[1] + b[1] + c[1]) / 3.0;
    Some(tile_uv_to_geodetic(zoom, x, y, cu, cv))
}

#[allow(clippy::too_many_arguments)]
fn project_subdivided_triangles(
    zoom: u8,
    x: u32,
    y: u32,
    anchor_geo: Geodetic,
    subdivided_uv: &[[[f64; 2]; 3]],
    shore: &Shore,
    radius_meters: f64,
) -> (Vec<WaterVertex>, Vec<u32>) {
    let anchor_u = unit_sphere_from_geodetic(&anchor_geo);
    let [east, north, up] = sphere_enu_basis(anchor_geo.lat_deg(), anchor_geo.lon_deg());
    let anchor_globe = anchor_u * radius_meters;
    let mut vertices = Vec::with_capacity(subdivided_uv.len());
    let mut indices = Vec::with_capacity(subdivided_uv.len().saturating_mul(3));
    let mut unique = std::collections::HashMap::new();
    // Cache each exact UV once. Shoreline refinement shares many edge
    // samples and the same two positions often occur in dozens of faces.
    for &tri in subdivided_uv {
        let mut projected = tri.map(|p| {
            *unique.entry(p.map(f64::to_bits)).or_insert_with(|| {
                let index = vertices.len();
                let position = project_uv(
                    zoom,
                    x,
                    y,
                    p,
                    radius_meters,
                    anchor_globe,
                    [east, north, up],
                );
                vertices.push(WaterVertex {
                    position,
                    shore_dist_m: shore.distance(p),
                });
                (index, DVec3::from_array(position.map(f64::from)))
            })
        });
        let [a, b, c] = projected.map(|(_, v)| v);
        if (b - a).cross(c - a).z < 0.0 {
            projected.swap(1, 2);
        }
        for (index, _) in projected {
            let Ok(index) = u32::try_from(index) else {
                return (Vec::new(), Vec::new());
            };
            indices.push(index);
        }
    }
    (vertices, indices)
}

pub(super) fn project_uv(
    zoom: u8,
    x: u32,
    y: u32,
    uv: [f64; 2],
    radius_meters: f64,
    anchor_globe: DVec3,
    basis: [DVec3; 3],
) -> [f32; 3] {
    let geo = tile_uv_to_geodetic(zoom, x, y, uv[0], uv[1]);
    let globe = unit_sphere_from_geodetic(&geo) * radius_meters;
    let delta = globe - anchor_globe;
    [
        delta.dot(basis[0]) as f32,
        delta.dot(basis[1]) as f32,
        delta.dot(basis[2]) as f32,
    ]
}

/// Default Earth globe radius helper matching `Body::EARTH`.
pub(crate) const fn earth_radius_m() -> f64 {
    Body::EARTH.radius_meters
}

fn triangulate_and_clip_polygon(poly: &WaterPolygon, out_tris_uv: &mut Vec<[[f64; 2]; 3]>) {
    let extent = poly.extent.max(1.0);
    let mut ring = clean_ring(&poly.exterior);
    if ring.len() < 3 {
        return;
    }
    let mut holes = Vec::new();
    for raw in &poly.holes {
        let hole = clean_ring(raw);
        if hole.len() >= 3 {
            holes.push(ring.len());
            ring.extend(hole);
        }
    }
    let raw_tris = triangulate_rings(&ring, &holes);
    let inv = 1.0 / extent;
    for [a, b, c] in raw_tris {
        let clipped = clip_triangle_to_unit_box([
            [a[0] * inv, a[1] * inv],
            [b[0] * inv, b[1] * inv],
            [c[0] * inv, c[1] * inv],
        ]);
        if clipped.len() >= 3 {
            let Some(&v0) = clipped.first() else {
                continue;
            };
            for idx in 1..clipped.len().saturating_sub(1) {
                if let (Some(&v1), Some(&v2)) = (clipped.get(idx), clipped.get(idx.wrapping_add(1)))
                    && cross2(v0, v1, v2).abs() > 1e-11
                {
                    out_tris_uv.push([v0, v1, v2]);
                }
            }
        }
    }
}

pub(super) fn clean_ring(raw: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::with_capacity(raw.len());
    for &p in raw {
        if let Some(prev) = out.last()
            && (prev[0] - p[0]).abs() < 1e-6
            && (prev[1] - p[1]).abs() < 1e-6
        {
            continue;
        }
        out.push(p);
    }
    if out.len() >= 2
        && let (Some(first), Some(last)) = (out.first(), out.last())
        && (first[0] - last[0]).abs() < 1e-6
        && (first[1] - last[1]).abs() < 1e-6
    {
        out.pop();
    }
    out
}

/// Retain native ring topology. Hand-bridging an island to the nearest
/// exterior vertex can cross a second island and leave a fan of missing faces.
pub(crate) fn triangulate_rings(vertices: &[[f64; 2]], holes: &[usize]) -> Vec<[[f64; 2]; 3]> {
    let mut indices = Vec::new();
    earcut::Earcut::new().earcut(vertices.iter().copied(), holes, &mut indices);
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|&[a, b, c]| Some([*vertices.get(a)?, *vertices.get(b)?, *vertices.get(c)?]))
        .collect()
}

pub(super) fn subdivide_tri_uv(
    tri: [[f64; 2]; 3],
    max_edge: f64,
    depth: u8,
    out: &mut Vec<[[f64; 2]; 3]>,
) {
    let [a, b, c] = tri;
    let d0 = (a[0] - b[0]).hypot(a[1] - b[1]);
    let d1 = (b[0] - c[0]).hypot(b[1] - c[1]);
    let d2 = (c[0] - a[0]).hypot(c[1] - a[1]);
    if depth == 0 || d0.max(d1).max(d2) <= max_edge {
        out.push(tri);
        return;
    }
    let mab = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
    let mbc = [0.5 * (b[0] + c[0]), 0.5 * (b[1] + c[1])];
    let mca = [0.5 * (c[0] + a[0]), 0.5 * (c[1] + a[1])];
    let next = depth.saturating_sub(1);
    subdivide_tri_uv([a, mab, mca], max_edge, next, out);
    subdivide_tri_uv([mab, b, mbc], max_edge, next, out);
    subdivide_tri_uv([mca, mbc, c], max_edge, next, out);
    subdivide_tri_uv([mab, mbc, mca], max_edge, next, out);
}

#[inline]
fn cross2(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

#[inline]
pub(super) fn point_in_tri(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let e0 = cross2(a, b, p);
    let e1 = cross2(b, c, p);
    let e2 = cross2(c, a, p);
    let has_pos = e0 > -1e-9 && e1 > -1e-9 && e2 > -1e-9;
    let has_neg = e0 < 1e-9 && e1 < 1e-9 && e2 < 1e-9;
    has_pos || has_neg
}
