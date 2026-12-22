//! Physically calibrated baked PBR surface finish for the Holybro X500 V2:
//! 2x2 twill carbon-fiber weave (albedo + tangent-space normal + roughness/AO),
//! brushed anodized aluminum micro-grain, and matte elastomer texture.

use glam::Vec3;

use crate::UsdMeshPart;
use crate::usd_aircraft::skin::{SkinLayout, SkinSample, SkinSource, SkinTexel};

/// X500 skin atlas resolution (`1024x1024` natively gives sub-mm texels on the
/// 500 mm quadrotor; `512x512` keeps `wasm32` memory compact).
pub(super) const SKIN_LAYOUT: SkinLayout = SkinLayout {
    side: if cfg!(target_arch = "wasm32") {
        512
    } else {
        1024
    },
    gutter: 3,
    half_orm: true,
};

#[derive(Clone, Copy)]
enum FinishKind {
    CarbonPlate,
    CarbonTube,
    BrushedAnodized,
    BrushedGunmetal,
    MattePolymer,
}

struct X500SkinSource {
    kinds: Vec<Option<FinishKind>>,
}

impl X500SkinSource {
    fn from_parts(parts: &[UsdMeshPart]) -> Self {
        Self {
            kinds: parts.iter().map(|p| classify(&p.prim_path)).collect(),
        }
    }
}

fn classify(path: &str) -> Option<FinishKind> {
    if path.ends_with("/BottomPlate")
        || path.ends_with("/TopPlate")
        || path.ends_with("/BatteryTray")
        || path.ends_with("/IsolatorPlate")
        || path.ends_with("/DamperPlate")
    {
        Some(FinishKind::CarbonPlate)
    } else if path.ends_with("/CarbonTubes")
        || path.ends_with("/PayloadRails")
        || path.ends_with("/Skids")
        || path.ends_with("/GpsMast")
    {
        Some(FinishKind::CarbonTube)
    } else if path.ends_with("/CncClamps")
        || path.ends_with("/RailPlate")
        || path.ends_with("/RailClamps")
        || path.ends_with("/MotorAndArm")
        || path.ends_with("/CameraBody")
        || path.ends_with("/Gear/Clamps")
        || path.ends_with("/Motors/Bases")
    {
        Some(FinishKind::BrushedAnodized)
    } else if path.ends_with("/UYoke") || path.ends_with("/PixhawkBody") {
        Some(FinishKind::BrushedGunmetal)
    } else if path.ends_with("/LipoPack") || path.ends_with("/GpsPuck") {
        Some(FinishKind::MattePolymer)
    } else {
        None
    }
}

pub(super) fn skinned(part: &UsdMeshPart) -> bool {
    classify(&part.prim_path).is_some()
}

pub(super) fn finish(asset: &mut crate::UsdAircraftAsset) {
    let source = X500SkinSource::from_parts(&asset.parts);
    asset.bake_skin(SKIN_LAYOUT, &source, skinned);
}

impl SkinSource for X500SkinSource {
    fn sample(&self, texel: &SkinTexel) -> SkinSample {
        let Some(Some(kind)) = self.kinds.get(texel.part).copied() else {
            return SkinSample {
                albedo: Vec3::splat(0.1),
                occlusion: 1.0,
                roughness: 0.5,
                metallic: 0.0,
                normal: texel.normal,
            };
        };
        match kind {
            FinishKind::CarbonPlate => sample_twill_carbon(texel, 0.003_2, false),
            FinishKind::CarbonTube => sample_twill_carbon(texel, 0.002_4, true),
            FinishKind::BrushedAnodized => {
                sample_brushed_metal(texel, Vec3::new(0.052, 0.055, 0.064), 0.84, 0.28)
            }
            FinishKind::BrushedGunmetal => {
                sample_brushed_metal(texel, Vec3::new(0.135, 0.142, 0.160), 0.86, 0.25)
            }
            FinishKind::MattePolymer => sample_matte_polymer(texel),
        }
    }
}

/// 2x2 diagonal twill woven carbon-fiber laminate with micro-curved tow normals,
/// anisotropic sheen modulation, and recessed interstitial resin troughs.
fn sample_twill_carbon(texel: &SkinTexel, tow_pitch_m: f32, satin_tube: bool) -> SkinSample {
    let p = texel.position / tow_pitch_m;
    let (u, v) = if satin_tube {
        // Stable radial-axial projection avoids stretching/moiré on splayed carbon tubes.
        let r_xy = texel.position.x.hypot(texel.position.y) / tow_pitch_m;
        (r_xy + p.z, p.x - p.y)
    } else {
        (p.x, p.y)
    };
    let cell_u = u.floor() as i32;
    let cell_v = v.floor() as i32;
    let fu = u - cell_u as f32;
    let fv = v - cell_v as f32;

    // 2x2 twill pattern: diagonal step of 2 over, 2 under.
    let phase = (cell_u.wrapping_add(cell_v)).rem_euclid(4);
    let warp_on_top = phase < 2;

    let (along, across, axis_t) = if warp_on_top {
        (fu, fv, texel.tangent)
    } else {
        (fv, fu, texel.bitangent)
    };
    let axis_b = if warp_on_top {
        texel.bitangent
    } else {
        texel.tangent
    };

    let cross_profile = (across * std::f32::consts::PI).sin();
    let along_profile = 0.86 + 0.14 * (along * std::f32::consts::PI).sin();
    let bump_gain = if satin_tube { 0.11 } else { 0.20 };
    let slope_across = (across * std::f32::consts::PI).cos() * bump_gain;
    let slope_along = (along * std::f32::consts::PI).cos() * (bump_gain * 0.3);

    let detail_fade = (1.0 - (texel.footprint_m / tow_pitch_m) * 0.6).clamp(0.12, 1.0);
    let normal = (texel.normal
        + axis_b * (slope_across * detail_fade)
        + axis_t * (slope_along * detail_fade))
        .normalize_or(texel.normal);

    let crest = (cross_profile * along_profile).clamp(0.0, 1.0);
    let fiber_sheen = if warp_on_top { 1.15 } else { 0.87 };
    let base = 0.024 + 0.036 * crest * fiber_sheen;
    let albedo = Vec3::new(base * 0.96, base * 0.98, base * 1.06);
    let roughness = if satin_tube {
        0.42 - 0.14 * crest
    } else {
        0.44 - 0.19 * crest
    };
    let metallic = 0.14 + 0.12 * crest;
    let occlusion = 0.86 + 0.14 * crest;

    SkinSample {
        albedo,
        occlusion,
        roughness,
        metallic,
        normal,
    }
}

fn sample_brushed_metal(
    texel: &SkinTexel,
    base_rgb: Vec3,
    metallic: f32,
    roughness_base: f32,
) -> SkinSample {
    let fine = hash2(
        texel.position.x * 1_400.0 + texel.position.z * 900.0,
        texel.position.y * 80.0,
    );
    let macro_var = hash2(
        texel.position.x * 35.0,
        texel.position.y * 35.0 + texel.position.z * 35.0,
    );
    let grain = (fine - 0.5) * 0.06 + (macro_var - 0.5) * 0.03;
    let fade = (1.0 - texel.footprint_m * 450.0).clamp(0.0, 1.0);
    let albedo = (base_rgb * (1.0 + grain * 1.4 * fade)).clamp(Vec3::ZERO, Vec3::ONE);
    let roughness = (roughness_base + grain * 0.45 * fade).clamp(0.14, 0.55);
    let normal = (texel.normal + texel.tangent * (grain * 0.16 * fade)).normalize_or(texel.normal);
    SkinSample {
        albedo,
        occlusion: 1.0,
        roughness,
        metallic,
        normal,
    }
}

fn sample_matte_polymer(texel: &SkinTexel) -> SkinSample {
    let n = hash2(
        texel.position.x * 900.0 + texel.position.z * 700.0,
        texel.position.y * 900.0,
    );
    let bump = (n - 0.5) * 0.05;
    let albedo = Vec3::new(0.072, 0.078, 0.090) * (1.0 + bump);
    let roughness = (0.48 + bump * 0.6).clamp(0.32, 0.72);
    let normal = (texel.normal + texel.tangent * (bump * 0.14)).normalize_or(texel.normal);
    SkinSample {
        albedo,
        occlusion: 1.0,
        roughness,
        metallic: 0.04,
        normal,
    }
}

fn hash2(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let mut h = (xi as u32)
        .wrapping_mul(0x27D4_EB2D)
        .wrapping_add((yi as u32).wrapping_mul(0x1656_67B1));
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    (h >> 8) as f32 / 16_777_216.0
}
