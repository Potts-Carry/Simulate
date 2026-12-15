//! Projection and per-slot uniform buffer packing for OSM water tiles.

use glam::{DMat3, DMat4, DVec3, Vec4Swizzles};
use maplibre::render::upload_queue::UploadQueue;
use sim_geo::Geodetic;

use crate::{
    ConformalFrameStamp, clip_from_anchor_enu,
    pose::{sphere_enu_basis, unit_sphere_from_geodetic},
};

use super::super::{
    SlotWaterFrame, WaterAtmosphereColors, WaterWeatherParams,
    level::CUTOUT_MSL_M,
    manager::DrawnWaterTile,
    mask::WATER_TILE_ZOOM,
    triangulate::{DecodedWaterTile, WaterVertex},
};
use super::{DRAW_BYTES, DRAW_STRIDE, GpuWaterTile, SlotWaterGpu, WaterDrawCmd, WaterDrawUniform};

pub(super) fn upload_water_tile(
    device: &wgpu::Device,
    queue: &UploadQueue,
    decoded: &DecodedWaterTile,
    generation: u64,
) -> Option<GpuWaterTile> {
    let count = u32::try_from(decoded.indices.len()).ok()?;
    if count == 0 || decoded.vertices.is_empty() {
        return None;
    }
    let buffer = |label: &str, contents: &[u8], usage| {
        queue.create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            },
        )
    };
    let make_vi = |v_lbl, i_lbl, verts: &[WaterVertex], idx: &[u32]| {
        (
            buffer(
                v_lbl,
                bytemuck::cast_slice(verts),
                wgpu::BufferUsages::VERTEX,
            ),
            buffer(i_lbl, bytemuck::cast_slice(idx), wgpu::BufferUsages::INDEX),
        )
    };
    let (vertices, indices) = make_vi(
        "osm water vertices",
        "osm water indices",
        &decoded.vertices,
        &decoded.indices,
    );
    let bridge_count = u32::try_from(decoded.bridge_indices.len())
        .ok()
        .filter(|&c| c > 0 && !decoded.bridge_vertices.is_empty())
        .unwrap_or(0);
    let (bridge_vertices, bridge_indices) = if bridge_count > 0 {
        let (vb, ib) = make_vi(
            "osm bridge stencil vertices",
            "osm bridge stencil indices",
            &decoded.bridge_vertices,
            &decoded.bridge_indices,
        );
        (Some(vb), Some(ib))
    } else {
        (None, None)
    };
    let instances = |label, count, contents| {
        let count = u32::try_from(count).ok().filter(|&n| n > 0)?;
        Some((buffer(label, contents, wgpu::BufferUsages::VERTEX), count))
    };
    Some(GpuWaterTile {
        generation,
        shoreline: instances(
            "shore segment endpoints",
            decoded.shoreline.len(),
            bytemuck::cast_slice(&decoded.shoreline),
        ),
        spray: instances(
            "surf origins",
            decoded.spray.len(),
            bytemuck::cast_slice(&decoded.spray),
        ),
        vertices,
        indices,
        bridge_vertices,
        bridge_indices,
        bridge_count,
    })
}

pub(super) fn pack_slot_draws(
    slot_gpu: &mut SlotWaterGpu,
    drawn: &[DrawnWaterTile],
    proj: &WaterProjection,
    frame: &SlotWaterFrame,
    atmo: WaterAtmosphereColors,
    weather: WaterWeatherParams,
    cutout_active: bool,
) -> usize {
    let shared = SharedUniformEnv::from_frame(frame, atmo, weather);
    let mut draw_idx = 0_usize;
    for tile in drawn {
        let is_inland = tile.patch.inland_sample.is_some();
        let Some(tile_height_m) = tile.render_level_m(cutout_active) else {
            continue;
        };
        let Some((clip_surf, enu_surf)) = proj.tile_transforms(tile.anchor_geo, tile_height_m)
        else {
            continue;
        };
        let cutout_offset = if cutout_active && !is_inland {
            let Some((clip_cut, enu_cut)) = proj.tile_transforms(tile.anchor_geo, CUTOUT_MSL_M)
            else {
                continue;
            };
            let Some(off) = write_uniform(
                &mut slot_gpu.scratch_uniforms,
                draw_idx,
                shared.to_uniform(
                    clip_cut,
                    enu_cut,
                    0.0,
                    (CUTOUT_MSL_M - frame.stamp.anchor.altitude_msl_m) as f32,
                ),
            ) else {
                break;
            };
            draw_idx = draw_idx.wrapping_add(1);
            Some(off)
        } else {
            None
        };
        let inland_flag = if is_inland { 1.0 } else { 0.0 };
        let Some(surface_offset) = write_uniform(
            &mut slot_gpu.scratch_uniforms,
            draw_idx,
            shared.to_uniform(
                clip_surf,
                enu_surf,
                inland_flag,
                (tile_height_m - frame.stamp.anchor.altitude_msl_m) as f32,
            ),
        ) else {
            break;
        };
        draw_idx = draw_idx.wrapping_add(1);
        let distance_sq = enu_surf.w_axis.xy().length_squared();
        let tile_m = std::f64::consts::TAU * proj.body_radius_m * tile.anchor_geo.lat_rad.cos()
            / f64::from(1_u32 << WATER_TILE_ZOOM);
        // Include the farthest corner and a margin for Mercator scale variation.
        let reach = (0.72 * tile_m) as f32;
        slot_gpu.commands.push(WaterDrawCmd {
            gpu_id: tile.gpu_id,
            indices: tile.patch.start..tile.patch.end,
            cutout_offset,
            surface_offset,
            spray: !is_inland
                && !frame.google_active
                && frame.stamp.anchor.altitude_msl_m.abs() < 350.0
                && distance_sq < (reach + 350.0).powi(2),
            // Include the diagonal of the local survey and its halo.
            shore: (enu_surf.w_axis.z.abs() < 1600.0 && distance_sq < (reach + 1200.0).powi(2))
                .then(|| super::super::shoreline::Transform::new(enu_surf, tile_height_m)),
        });
    }
    draw_idx
}

#[derive(Clone, Copy)]
struct SharedUniformEnv {
    sun: [f32; 4],
    moon: [f32; 4],
    sky_zenith: [f32; 4],
    sky_horizon: [f32; 4],
    sun_color: [f32; 3],
    weather: [f32; 4],
    water_opt: [f32; 4],
    surface: [f32; 2],
}

impl SharedUniformEnv {
    fn from_frame(
        frame: &SlotWaterFrame,
        atmo: WaterAtmosphereColors,
        weather: WaterWeatherParams,
    ) -> Self {
        const WAVE_WRAP_M: f64 = 16_384.0;
        let moon_vec = frame.moon_enu.unwrap_or(DVec3::NEG_Z);
        let r_earth = frame.stamp.render_body.radius_meters;
        let lat_rad = frame.stamp.anchor.lat_deg.to_radians();
        let lon_rad = frame.stamp.anchor.lon_deg.to_radians();
        let merc_y = (lat_rad * 0.5 + std::f64::consts::FRAC_PI_4)
            .clamp(1e-5, std::f64::consts::FRAC_PI_2 - 1e-5)
            .tan()
            .ln();
        let anchor_merc_x = (r_earth * lon_rad).rem_euclid(WAVE_WRAP_M) as f32;
        let anchor_merc_y = (r_earth * merc_y).rem_euclid(WAVE_WRAP_M) as f32;
        let inv_cos_lat = (1.0 / lat_rad.cos().abs().max(0.15)) as f32;
        let [zr, zg, zb] = atmo.zenith_rgb;
        let [hr, hg, hb] = atmo.horizon_rgb;
        Self {
            sun: [
                frame.sun_enu.x as f32,
                frame.sun_enu.y as f32,
                frame.sun_enu.z as f32,
                frame.daylight,
            ],
            moon: [
                moon_vec.x as f32,
                moon_vec.y as f32,
                moon_vec.z as f32,
                atmo.moon_visibility,
            ],
            sky_zenith: [zr, zg, zb, frame.elapsed_s],
            sky_horizon: [hr, hg, hb, atmo.extinction_per_m],
            sun_color: atmo.sun_rgb,
            weather: [
                weather.wind_speed_m_s,
                weather.wind_from_deg,
                weather.cloud_cover,
                weather.chop_scale,
            ],
            water_opt: [weather.turbidity, anchor_merc_x, anchor_merc_y, inv_cos_lat],
            surface: [
                super::super::manager::water_radius_m(r_earth, frame.stamp.anchor.lat_deg) as f32,
                r_earth.recip() as f32,
            ],
        }
    }
    fn to_uniform(
        self,
        clip_from_tile: glam::Mat4,
        enu_from_tile: glam::Mat4,
        is_inland: f32,
        level: f32,
    ) -> WaterDrawUniform {
        let [r, g, b] = self.sun_color;
        let [extent, inv_radius] = self.surface;
        WaterDrawUniform {
            clip_from_tile: clip_from_tile.to_cols_array_2d(),
            enu_from_tile: enu_from_tile.to_cols_array_2d(),
            sun: self.sun,
            moon: self.moon,
            sky_zenith: self.sky_zenith,
            sky_horizon: self.sky_horizon,
            sun_color: [r, g, b, is_inland],
            weather: self.weather,
            water_opt: self.water_opt,
            surface: [extent, inv_radius, level, 0.0],
        }
    }
}

fn write_uniform(scratch: &mut [u8], draw_idx: usize, uniform: WaterDrawUniform) -> Option<u32> {
    let byte_offset = draw_idx.saturating_mul(DRAW_STRIDE as usize);
    let dst = scratch.get_mut(byte_offset..byte_offset.saturating_add(DRAW_BYTES))?;
    dst.copy_from_slice(bytemuck::bytes_of(&uniform));
    u32::try_from(byte_offset).ok()
}

pub(super) struct WaterProjection {
    clip_from_anchor: DMat4,
    anchor_from_globe: DMat3,
    anchor_u: DVec3,
    r_anchor: f64,
    body_radius_m: f64,
}

impl WaterProjection {
    pub(super) fn from_stamp(stamp: &ConformalFrameStamp) -> Option<Self> {
        let body_radius_m = stamp.render_body.radius_meters;
        if !body_radius_m.is_finite() || body_radius_m <= 0.0 {
            return None;
        }
        let [ae, an, au] = sphere_enu_basis(stamp.anchor.lat_deg, stamp.anchor.lon_deg);
        let anchor_from_globe = DMat3::from_cols(ae, an, au).transpose();
        let anchor_geo = Geodetic::from_degrees(
            stamp.anchor.lat_deg,
            stamp.anchor.lon_deg,
            stamp.anchor.altitude_msl_m,
        );
        let anchor_u = unit_sphere_from_geodetic(&anchor_geo);
        Some(Self {
            clip_from_anchor: clip_from_anchor_enu(stamp),
            anchor_from_globe,
            anchor_u,
            r_anchor: body_radius_m + stamp.anchor.altitude_msl_m,
            body_radius_m,
        })
    }

    fn tile_transforms(
        &self,
        anchor_geo: Geodetic,
        height_msl_m: f64,
    ) -> Option<(glam::Mat4, glam::Mat4)> {
        let point_u = unit_sphere_from_geodetic(&anchor_geo);
        if self.anchor_u.dot(point_u) <= 0.0 {
            return None;
        }
        let r_point = self.body_radius_m + height_msl_m;
        let delta_globe = point_u * r_point - self.anchor_u * self.r_anchor;
        let pos_anchor_enu = self.anchor_from_globe * delta_globe;
        let [pe, pn, pu] = sphere_enu_basis(anchor_geo.lat_deg(), anchor_geo.lon_deg());
        let tile_to_anchor_rot = self.anchor_from_globe * DMat3::from_cols(pe, pn, pu);
        // Vertices were projected on the zero-height sphere. Elevating
        // only the tile centres would pull opposite edges of neighbouring
        // lake tiles apart by tile_width * height / radius.
        let scale = r_point / self.body_radius_m;
        let enu_from_tile =
            DMat4::from_translation(pos_anchor_enu) * DMat4::from_mat3(tile_to_anchor_rot * scale);
        let clip_from_tile = self.clip_from_anchor * enu_from_tile;
        Some((clip_from_tile.as_mat4(), enu_from_tile.as_mat4()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_water_tiles_agree_at_an_elevated_shore() -> Result<(), &'static str> {
        let center = Geodetic::from_degrees(46.713, 7.995, 0.0);
        let unit = unit_sphere_from_geodetic(&center);
        let radius = 6_378_137.0;
        let [e, n, u] = sphere_enu_basis(center.lat_deg(), center.lon_deg());
        let projection = WaterProjection {
            clip_from_anchor: DMat4::IDENTITY,
            anchor_from_globe: DMat3::from_cols(e, n, u).transpose(),
            anchor_u: unit,
            r_anchor: radius + 3_500.0,
            body_radius_m: radius,
        };
        for lon in [7.973, 8.017] {
            let anchor = Geodetic::from_degrees(46.713, lon, 0.0);
            let delta = (unit - unit_sphere_from_geodetic(&anchor)) * radius;
            let [e, n, u] = sphere_enu_basis(anchor.lat_deg(), anchor.lon_deg());
            let local = DMat3::from_cols(e, n, u).transpose() * delta;
            let (_, enu) = projection
                .tile_transforms(anchor, 560.0)
                .ok_or("not visible")?;
            let point = enu.transform_point3(local.as_vec3());
            assert!(point.truncate().length() < 0.001);
            assert!((point.z + 2940.0).abs() < 0.001);
        }
        Ok(())
    }
}
