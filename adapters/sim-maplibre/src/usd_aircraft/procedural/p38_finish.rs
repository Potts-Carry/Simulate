//! Finish of the P-38G's parts: its stressed skin is painted by the baked
//! [`P38Skin`]; the few painted parts outside it (wheel wells, coolant and
//! oil flaps) keep the shader's procedural weathering.

use std::borrow::Cow;

use sim_p38g::{P38Skin, SkinQuery};

use super::assemble_with_occlusion;
use crate::usd_aircraft::finish::SurfaceDetail;
use crate::usd_aircraft::skin::{SkinLayout, SkinSample, SkinSource, SkinTexel};
use crate::usd_aircraft::{UsdAircraftAsset, cabin_light};
use crate::{MapAdapterError, UsdMeshPart};

/// Compact ambient occlusion table baked ahead of time for the airframe.
#[cfg(not(feature = "web-lazy-hangar"))]
const P38G_OCCLUSION: &[u8] = include_bytes!("../builtin/data/p38g.ao");
/// Daylight through the canopy, traced ahead of time for the same parts.
#[cfg(not(feature = "web-lazy-hangar"))]
const P38G_CABIN_LIGHT: &[u8] = include_bytes!("../builtin/data/p38g.light");

/// The shipped occlusion table.
pub(super) fn occlusion() -> Result<Cow<'static, [u8]>, MapAdapterError> {
    #[cfg(not(feature = "web-lazy-hangar"))]
    {
        Ok(P38G_OCCLUSION.into())
    }
    #[cfg(feature = "web-lazy-hangar")]
    {
        crate::usd_aircraft::runtime_packs::runtime_ao_bytes("p38g", "ao/p38g.ao").map(Cow::from)
    }
}

fn cockpit_light() -> Result<Cow<'static, [u8]>, MapAdapterError> {
    #[cfg(not(feature = "web-lazy-hangar"))]
    {
        Ok(P38G_CABIN_LIGHT.into())
    }
    #[cfg(feature = "web-lazy-hangar")]
    {
        crate::usd_aircraft::runtime_packs::runtime_ao_bytes("p38g", "ao/p38g.light").map(Cow::from)
    }
}

/// Assembles `parts`, lit from the shipped tables.
pub(super) fn light(parts: Vec<UsdMeshPart>) -> Result<UsdAircraftAsset, MapAdapterError> {
    let mut asset = assemble_with_occlusion("p38g", parts, Some(&occlusion()?))?;
    if !cabin_light::apply(&mut asset.parts, &cockpit_light()?) {
        tracing::error!("the P-38G cabin-light table does not fit; the cockpit is lit evenly");
    }
    Ok(asset)
}

/// The P-38G's bake: 4096 texels a side natively (~4 mm/texel) and 2048 on
/// single-threaded `wasm32` (4x fewer texels and CPU/GPU bytes), with the
/// occlusion/roughness/metallic pack at half that.
pub(super) const SKIN_LAYOUT: SkinLayout = SkinLayout {
    side: if cfg!(target_arch = "wasm32") {
        2048
    } else {
        4096
    },
    gutter: 4,
    half_orm: true,
};

/// [`P38Skin`] asked for each texel of the bake.
pub(super) struct P38SkinSource {
    pub(super) skin: P38Skin,
    /// Prim path of each part, by index.
    pub(super) paths: Vec<String>,
}

impl SkinSource for P38SkinSource {
    fn sample(&self, texel: &SkinTexel) -> SkinSample {
        let part = self.paths.get(texel.part).map_or("", String::as_str);
        let paint = self.skin.sample(&SkinQuery {
            part,
            position: texel.position,
            normal: texel.normal,
            tangent: texel.tangent,
            bitangent: texel.bitangent,
            sky: texel.occlusion,
            footprint_m: texel.footprint_m,
        });
        SkinSample {
            albedo: paint.albedo,
            occlusion: paint.occlusion,
            roughness: paint.roughness,
            metallic: paint.metallic,
            normal: paint.normal,
        }
    }
}

/// Paints the assembled P-38G: bakes `skin` onto its stressed skin.
pub(super) fn finish(asset: &mut crate::UsdAircraftAsset, skin: P38Skin) {
    let source = P38SkinSource {
        skin,
        paths: asset.parts.iter().map(|p| p.prim_path.clone()).collect(),
    };
    asset.bake_skin(SKIN_LAYOUT, &source, skinned);
}

/// Whether `part` is painted by the P-38G's skin.
pub(super) fn skinned(part: &UsdMeshPart) -> bool {
    P38Skin::paints(&part.prim_path)
}

/// The procedural finish of an unskinned part at `prim_path`.
pub(super) fn detail(prim_path: &str) -> SurfaceDetail {
    let path = prim_path.trim_start_matches("/P38g/");
    match path {
        p if p.ends_with("/BayInterior") || p.starts_with("Cooling/") => SurfaceDetail {
            panel_pitch_m: [0.0; 3],
            weathering: 0.6,
            ..SurfaceDetail::default()
        },
        p if p.starts_with("Gear/") || p.contains("/Blade") => SurfaceDetail {
            grain_pitch_m: if p.contains("Wheel") && !p.ends_with("Hub") {
                0.004
            } else {
                0.0018
            },
            weathering: if p.ends_with("Piston") { 0.0 } else { 0.19 },
            ..SurfaceDetail::default()
        },
        // Riveted sheet seams between the cockpit's wall frames and along its
        // stringers, scuffed and grimy.
        "CockpitInterior/TubAndBulkheads" => SurfaceDetail {
            panel_pitch_m: [0.0, 0.24, 0.24],
            weathering: 0.35,
            ..SurfaceDetail::default()
        },
        "CockpitInterior/Consoles"
        | "CockpitInterior/WallFrames"
        | "CockpitInterior/BucketSeat" => SurfaceDetail {
            panel_pitch_m: [0.0; 3],
            weathering: 0.3,
            grain_pitch_m: 0.0025,
            ..SurfaceDetail::default()
        },
        // Optical glass, smooth machined gunsight mounts/fittings, and bright
        // fasteners must not receive coarse cockpit paint grain or weathering.
        p if p.starts_with("CockpitInterior/Gunsight")
            || p.contains("/CoverGlass")
            || p.ends_with("Glass")
            || p.ends_with("Lens")
            || p.ends_with("/SnapHeads")
            || p.ends_with("/Toggles") =>
        {
            SurfaceDetail::default()
        }
        // Every other painted cockpit part keeps its paint's handled, uneven
        // look; the instruments' printed faces and moving parts do not.
        p if p.starts_with("CockpitInterior/") && !p.starts_with("CockpitInterior/Instruments") => {
            SurfaceDetail {
                panel_pitch_m: [0.0; 3],
                weathering: 0.2,
                grain_pitch_m: 0.0016,
                ..SurfaceDetail::default()
            }
        }
        _ => SurfaceDetail::default(),
    }
}
