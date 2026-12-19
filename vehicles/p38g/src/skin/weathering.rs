//! Operational wear for camouflaged P-38G finishes:
//! - [`WearProfile::Field`]: a 339th FS P-38G after months on Guadalcanal's
//!   fields in 1943 (USMC 127-GR-8-72001, 43-2239 at Fighter 2; USAAF
//!   342-FH-3A43494): sun-faded olive drab mottled by touch-ups, turbo soot,
//!   nose gun-blast soot, nacelle oil streaks, and chipped wing walkways.
//! - [`WearProfile::Restored`]: preserved airshow satin finish (`41-7630`
//!   `"Glacier Girl"`), retaining crisp panel shading and light operational
//!   turbo trace without tropical sun-chalking or heavy chipping.

use glam::Vec3;

use super::anchors::Anchors;
use super::noise;

/// Bare 24S-T clad aluminium where the paint is worn through.
const ALUMINIUM: Vec3 = Vec3::new(0.62, 0.64, 0.66);
/// Turbo and gun-muzzle exhaust soot.
const SOOT: Vec3 = Vec3::new(0.022, 0.021, 0.020);
/// Distance aft of a turbo over which its soot thins to a third: the stain on
/// 339th FS booms runs most of the way to the radiators (USAAF photos of
/// 43-2239 and 43-2242, Fighter Two, 1943).
const SOOT_REACH_M: f32 = 3.2;
/// Engine oil and the dust it gathers.
const OIL: Vec3 = Vec3::new(0.048, 0.039, 0.024);

/// Nose weapon muzzle positions (aircraft frame, metres) for gun-blast soot.
const GUN_MUZZLES: &[Vec3] = &[
    Vec3::new(0.0, 3.52, 0.036),
    Vec3::new(0.116, 3.42, 0.21),
    Vec3::new(-0.116, 3.28, 0.21),
    Vec3::new(0.2475, 2.89, 0.108),
    Vec3::new(-0.2475, 2.89, 0.108),
];

/// Operational weathering intensity for a camouflaged livery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WearProfile {
    /// Heavy Pacific-theater combat wear (`miss-virginia`, Guadalcanal 1943).
    Field,
    /// Well-maintained restored warbird satin sheen (`glacier-girl`, `NX17630`).
    Restored,
}

/// The worn finish at a point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Worn {
    pub(crate) albedo: Vec3,
    pub(crate) roughness: f32,
    pub(crate) metallic: f32,
}

/// What wear acts on: the point, its paint, and how exposed it is.
pub(crate) struct Exposure {
    pub(crate) position: Vec3,
    pub(crate) normal: Vec3,
    /// Vertex-baked open sky, `1` fully open.
    pub(crate) sky: f32,
    /// Neutral Gray 43 share (`0.0` = Olive Drab 41, `1.0` = Neutral Gray 43).
    pub(crate) gray_blend: f32,
    /// Fresh paint on a serviced panel reduces sun fading under its markings.
    pub(crate) touch_up: f32,
    /// Per-panel deterministic tone variation (`0..1`).
    pub(crate) sheet_tone: f32,
    pub(crate) on_nacelle: bool,
    pub(crate) on_nose: bool,
    /// Distance to the nearest panel seam, inches: edges chip first.
    pub(crate) seam_in: f32,
    /// Whether the point is on the wing, where crews walk.
    pub(crate) on_wing: bool,
    pub(crate) profile: WearProfile,
}

/// Wears `albedo` and `roughness` at `at`.
pub(crate) fn wear(anchors: &Anchors, at: &Exposure, albedo: Vec3, roughness: f32) -> Worn {
    let p = at.position;
    let mut worn = Worn {
        albedo,
        roughness,
        metallic: 0.0,
    };
    if at.profile == WearProfile::Restored {
        restored_sheen(&mut worn, at);
        if at.on_nacelle {
            soot(&mut worn, anchors, p, at.normal, 0.34, 1.5);
        }
        return worn;
    }
    fade(&mut worn, at);
    grime(&mut worn, at);
    if at.on_nacelle {
        soot(&mut worn, anchors, p, at.normal, 1.55, SOOT_REACH_M);
        oil(&mut worn, anchors, p, at.normal, 0.70);
        cowl_streaks(&mut worn, anchors, p, at.normal);
    }
    if at.on_nose {
        gun_blast_soot(&mut worn, p, at.normal);
    }
    chips(&mut worn, anchors, at);
    worn
}

/// Subtle panel-to-panel sheen and seam depth for restored satin warbird paint.
fn restored_sheen(worn: &mut Worn, at: &Exposure) {
    let fine = noise::fractal(at.position, 14.0) - 0.5;
    let panel = (at.sheet_tone - 0.5) * 0.07;
    let wash = smooth(0.85, 0.04, at.seam_in) * 0.14;
    let hidden = (1.0 - at.sky).clamp(0.0, 1.0);
    worn.albedo *= (1.0 + panel + 0.05 * fine) * (1.0 - wash) * (1.0 - 0.10 * hidden);
    worn.roughness = (worn.roughness + 0.05 * fine + 0.10 * wash).clamp(0.32, 0.78);
}

/// Sun fading: olive drab on top turns lighter, greyer and browner, in
/// blotches; neutral gray below barely changes.
fn fade(worn: &mut Worn, at: &Exposure) {
    let up = at.normal.z.clamp(0.0, 1.0);
    let sun = (0.25 + 0.75 * up) * at.sky.clamp(0.0, 1.0);
    let broad = noise::fractal(at.position, 1.2);
    let fine = noise::fractal(at.position, 45.0);
    let olive_strength = 0.85 * (1.0 - 0.5 * at.touch_up);
    let strength = olive_strength + (0.22 - olive_strength) * at.gray_blend;
    let fade = (strength * sun * (0.45 + 0.3 * broad + 0.25 * fine)).clamp(0.0, 1.0);
    let luma = worn.albedo.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let chalked = Vec3::splat(luma) * Vec3::new(1.12, 1.04, 0.86) * 1.72 + Vec3::splat(0.011);
    let headroom = (1.0 - worn.albedo.max_element()).max(0.0);
    let lift = (chalked - worn.albedo).max_element().max(1e-6);
    worn.albedo = worn
        .albedo
        .lerp(chalked, fade * 0.88 * (headroom / lift).min(1.0));
    worn.roughness = (worn.roughness + 0.18 * fade).min(0.94);
}

/// Dust and dirt settle where the sky and the rain do not reach.
fn grime(worn: &mut Worn, at: &Exposure) {
    let hidden = (1.0 - at.sky).clamp(0.0, 1.0);
    let streak = noise::value(at.position * Vec3::new(9.0, 0.6, 9.0));
    let wash = smooth(1.35, 0.04, at.seam_in) * (0.10 + 0.26 * streak);
    let mottling = noise::fractal(at.position, 7.0) - 0.5;
    let dust = 0.30 * hidden * (0.6 + 0.4 * streak);
    worn.albedo *= (1.0 - dust) * (1.0 - wash) * (1.0 + 0.32 * mottling);
    worn.roughness += 0.14 * mottling + 0.16 * wash;
}

/// Subtle cordite & powder residue trailing aft from the nose 20 mm cannon and
/// four .50 cal Browning muzzles across the nose cap skin.
fn gun_blast_soot(worn: &mut Worn, p: Vec3, n: Vec3) {
    if p.y < 2.15 {
        return;
    }
    let mut deposit = 0.0_f32;
    for &muzzle in GUN_MUZZLES {
        let aft = muzzle.y - p.y;
        if !(0.0..=0.95).contains(&aft) {
            continue;
        }
        let spread = 0.055 + 0.10 * aft;
        let radial = (p.x - muzzle.x).hypot(p.z - muzzle.z);
        let grain = 0.65 + 0.35 * noise::value(Vec3::new(p.x * 36.0, p.y * 2.5, p.z * 36.0));
        let plume = (-aft / 0.38).exp()
            * smooth(0.0, 0.06, aft)
            * smooth(spread, spread * 0.22, radial)
            * smooth(-0.2, 0.35, n.z + 0.35)
            * grain;
        deposit = deposit.max(plume);
    }
    let d = (deposit * 0.48).clamp(0.0, 0.52);
    if d > 0.0 {
        worn.albedo = worn.albedo.lerp(SOOT, d);
        worn.roughness += (0.90 - worn.roughness) * d;
    }
}

/// Turbosupercharger exhaust: from each wheel's buckets the gas streams aft
/// over the boom top and turbo shroud, spreading and thinning.
pub(crate) fn soot(
    worn: &mut Worn,
    anchors: &Anchors,
    p: Vec3,
    n: Vec3,
    intensity: f32,
    reach_m: f32,
) {
    for turbo in anchors.turbo {
        if turbo == Vec3::ZERO || p.x * turbo.x <= 0.0 {
            continue;
        }
        let aft = turbo.y - p.y;
        if aft < -0.10 {
            continue;
        }
        let spread = 0.16 + 0.09 * aft.max(0.0);
        let lateral = (p.x - turbo.x).abs();
        let above = (p.z - (turbo.z - 0.25)).max(0.0);
        let streaks = 0.55 + 0.45 * noise::value(Vec3::new(p.x * 22.0, p.y * 0.8, 3.0));
        let deposit = (-aft.max(0.0) / reach_m).exp()
            * smooth(-0.10, 0.04, aft)
            * smooth(spread, spread * 0.4, lateral)
            * smooth(0.0, 0.12, above)
            * smooth(-0.3, 0.3, n.z)
            * streaks;
        let d = (deposit * intensity).clamp(0.0, 0.94);
        worn.albedo = worn.albedo.lerp(SOOT, d);
        worn.roughness += (0.90 - worn.roughness) * d;
        worn.metallic *= 1.0 - 0.85 * d;
    }
}

/// Oil seeping from the cowl seams and the oil cooler runs aft along the
/// nacelle bellies in thin streaks.
pub(crate) fn oil(worn: &mut Worn, anchors: &Anchors, p: Vec3, n: Vec3, intensity: f32) {
    let lateral = (p.x.abs() - anchors.boom_x).abs();
    if lateral > 0.45 || n.z > -0.2 {
        return;
    }
    let below = (-n.z).clamp(0.0, 1.0);
    let lines = noise::value(Vec3::new(p.x * 30.0, p.y * 0.35, 7.0));
    let runs = smooth(0.55, 0.85, lines) * below * smooth(0.45, 0.15, lateral);
    let along = smooth(2.6, 1.6, p.y) * smooth(-4.5, -0.5, p.y);
    let d = (runs * along * intensity).clamp(0.0, 1.0);
    worn.albedo = worn.albedo.lerp(OIL, d);
    worn.roughness += (0.25 - worn.roughness) * d * 0.8;
    worn.metallic *= 1.0 - 0.6 * d;
}

/// Oil, exhaust and hand grime down the nacelles' sides from the cowl
/// seams and exhaust shrouds, running aft and down in soft streaks: the
/// blotched cowls of 43-2239 (USAAF photo, Fighter Two, 1943).
fn cowl_streaks(worn: &mut Worn, anchors: &Anchors, p: Vec3, n: Vec3) {
    let lateral = (p.x.abs() - anchors.boom_x).abs();
    if lateral > 0.7 || n.z.abs() > 0.75 {
        return;
    }
    let along = smooth(anchors.nose_y - 0.2, anchors.nose_y - 0.9, p.y) * smooth(-2.2, -0.6, p.y);
    let blotch = noise::fractal(p, 3.7);
    let lines = noise::value(Vec3::new(
        (p.z - 0.22 * p.y) * 31.0 + blotch * 1.7,
        p.x * 4.0,
        p.y * 2.3,
    ));
    let side = smooth(0.75, 0.4, n.z.abs()) * smooth(0.7, 0.45, lateral);
    let d = side * along * smooth(0.30, 0.78, blotch) * (0.14 + 0.40 * lines);
    worn.albedo = worn.albedo.lerp(OIL, d);
    worn.roughness += (0.4 - worn.roughness) * d * 0.6;
}

/// Paint worn through to aluminium: the inner wing walkways either side of
/// the gondola, and the leading edges the slipstream sandblasts.
fn chips(worn: &mut Worn, anchors: &Anchors, at: &Exposure) {
    let p = at.position;
    let walkway = if at.on_wing
        && at.normal.z > 0.6
        && p.x.abs() < anchors.boom_x - 0.5
        && p.x.abs() > 0.55
    {
        anchors.wing_chord(p.x).map_or(0.0, |(lead, trail)| {
            let from_trail = (p.y - trail) / (lead - trail).max(0.1);
            smooth(0.75, 0.2, from_trail) * smooth(1.6, 0.8, p.x.abs())
        })
    } else {
        0.0
    };
    let leading = smooth(0.2, 0.75, at.normal.y) * smooth(-0.2, 0.3, at.normal.z + 0.3);
    let edge = smooth(1.2, 0.2, at.seam_in) * at.normal.z.clamp(0.0, 1.0);
    let grain = noise::fractal(p, 34.0);
    let exposure = (walkway * 0.65 + leading * 0.3 + edge * 0.35).clamp(0.0, 1.0);
    let chipped = smooth(1.0 - exposure * 0.45, 1.0 - exposure * 0.45 + 0.03, grain);
    if chipped > 0.0 {
        worn.albedo = worn.albedo.lerp(ALUMINIUM, chipped);
        worn.roughness += (0.34 - worn.roughness) * chipped;
        worn.metallic = chipped * 0.82;
    }
    worn.albedo *= 1.0 + 0.25 * walkway * noise::value(p * 7.0);
}

/// Hermite step from `edge0` to `edge1` (either order).
pub(crate) fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
