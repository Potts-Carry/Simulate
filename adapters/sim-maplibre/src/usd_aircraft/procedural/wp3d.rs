//! The Lockheed WP-3D Orion composed from the standalone `sim-wp3d` vehicle crate.

use std::borrow::Cow;
use std::sync::Arc;

use super::{assemble, assemble_with_occlusion, wp3d_finish};
use crate::MapAdapterError;
use crate::usd_aircraft::{
    PartRole, PbrMaterial, SurfaceDetail, UsdAircraftAsset, UsdMeshPart, cabin_light,
    dials::DisplayAtlas, occlusion,
};

/// Compact ambient occlusion table baked ahead of time for everything either tail carries.
#[cfg(not(feature = "web-lazy-hangar"))]
const WP3D_OCCLUSION: &[u8] = include_bytes!("../builtin/data/wp3d.ao");
/// Daylight through the windows, baked ahead of time for the same parts.
#[cfg(not(feature = "web-lazy-hangar"))]
const WP3D_CABIN_LIGHT: &[u8] = include_bytes!("../builtin/data/wp3d.light");

/// The shipped occlusion and cabin-light tables.
fn shipped_tables() -> Result<[Cow<'static, [u8]>; 2], MapAdapterError> {
    #[cfg(not(feature = "web-lazy-hangar"))]
    {
        Ok([WP3D_OCCLUSION.into(), WP3D_CABIN_LIGHT.into()])
    }
    #[cfg(feature = "web-lazy-hangar")]
    {
        let entry = |path| crate::usd_aircraft::runtime_packs::runtime_ao_bytes("wp3d", path);
        Ok([entry("ao/wp3d.ao")?.into(), entry("ao/wp3d.light")?.into()])
    }
}

/// Lights `parts`, everything either tail carries, from the shipped tables.
fn light(parts: Vec<UsdMeshPart>) -> Result<UsdAircraftAsset, MapAdapterError> {
    let [occlusion, windows] = shipped_tables()?;
    let mut asset = assemble_with_occlusion("wp3d", parts, Some(&occlusion))?;
    if !cabin_light::apply(&mut asset.parts, &windows) {
        tracing::error!("the WP-3D cabin-light table does not fit; the cabin is lit evenly");
    }
    Ok(asset)
}

/// Every part of both tails, unskinned, with its dials faced: what the table covers.
pub(in crate::usd_aircraft) fn faced_parts()
-> Result<(Vec<UsdMeshPart>, DisplayAtlas), MapAdapterError> {
    let prims = sim_wp3d::wp3d_mesh_prims();
    let mut parts: Vec<UsdMeshPart> = prims.into_iter().map(wp3d_finish::wp3d_part).collect();
    let atlas = wp3d_finish::wp3d_dials(&mut parts)?;
    Ok((parts, atlas))
}

impl UsdAircraftAsset {
    /// Builds a Lockheed WP-3D Orion NOAA Hurricane Hunter (`N43RF` "Miss Piggy", classic
    /// NOAA livery) from the standalone `sim-wp3d` vehicle crate (`vehicles/wp3d`), with
    /// its flight deck and mission cabin displays baked from `instruments/wp3d-orion`.
    pub fn wp3d() -> Result<Self, MapAdapterError> {
        Self::wp3d_livery("n43rf")
    }

    /// Builds a Lockheed WP-3D Orion dressed in classic NOAA catalog livery `livery_id`
    /// (`"n43rf"` "Miss Piggy" or `"n42rf"` "Kermit").
    pub fn wp3d_livery(livery_id: &str) -> Result<Self, MapAdapterError> {
        let livery = sim_wp3d::Wp3dLivery::from_id(livery_id).unwrap_or_default();
        let prims = sim_wp3d::wp3d_airframe_prims(livery);
        let skin = sim_wp3d::Wp3dSkin::for_livery(&prims, livery).map_err(|err| {
            MapAdapterError::OpenUsd {
                detail: format!("WP-3D skin: {err}"),
            }
        })?;
        let (parts, atlas) = faced_parts()?;
        let mut parts = light(parts)?.parts;
        parts.retain(|part| livery.carries(&part.prim_path));
        let mut asset = Self::from_parts(parts);
        asset.enclosed_cabin = true;
        asset.display_atlas = Some(Arc::new(atlas));
        asset.uv_flood_lamp_m =
            Some(glam::Vec3::from_array(sim_wp3d::wp3d_flood_lamp_m()).as_dvec3());
        wp3d_finish::finish(&mut asset, skin);
        Ok(asset)
    }

    /// Builds the WP-3D geometry in uniform neutral matte clay (no skin bake) for
    /// silhouette, bevel, and surface-continuity visual inspection. Shows `N43RF`, the default.
    pub fn wp3d_clay() -> Result<Self, MapAdapterError> {
        let prims = sim_wp3d::wp3d_airframe_prims(sim_wp3d::Wp3dLivery::default());
        let mut parts: Vec<UsdMeshPart> = prims.into_iter().map(wp3d_finish::wp3d_part).collect();
        for part in &mut parts {
            if matches!(part.role, PartRole::CabinGlass | PartRole::PropellerDisc) {
                continue;
            }
            part.material = PbrMaterial {
                diffuse_rgb: [0.52, 0.52, 0.52],
                emissive_rgb: [0.0; 3],
                metallic: 0.0,
                roughness: 0.78,
                opacity: 1.0,
            };
            part.detail = SurfaceDetail::default();
        }
        let (faced, _) = faced_parts()?;
        let donor = light(faced)?;
        let mut asset = if occlusion::reuse_baked_by_path(&mut parts, &donor) {
            Self::from_parts(parts)
        } else {
            assemble("wp3d_clay", parts)?
        };
        asset.enclosed_cabin = true;
        Ok(asset)
    }
}
