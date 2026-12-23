//! Classic NOAA `"UNITED STATES DEPT. OF COMMERCE"` base paint scheme for the
//! Lockheed WP-3D Orion (`N43RF` "Miss Piggy" primary / `N42RF` "Kermit"
//! secondary), calibrated directly to `user_01` and `user_02`.

use glam::Vec3;

use super::Wp3dLivery;
use super::anchors::Anchors;
use super::noise::{interp_knots, smooth};
use crate::drawing::{
    LF_RADOME_BOTTOM_WL_IN, LF_RADOME_FS_IN, LF_RADOME_HALF_WIDTH_IN, NOSE_GUST_PROBE_IN,
    PORT_WINGTIP_PROBE_IN,
};
use crate::stations::{NACELLE_SPECS, fin_leading_edge_fs};

/// Gloss White (FED-STD-595 17875, 0.83..0.85 linear so midday sun never clips).
pub(crate) const WHITE_RGB: Vec3 = Vec3::new(0.84, 0.85, 0.83);
/// Light Gull Grey (FED-STD-595 16440) for lower belly, wings, H-tail, and 4x nacelles.
pub(crate) const GULL_GREY_RGB: Vec3 = Vec3::new(0.47, 0.49, 0.48);
/// NOAA Classic Cerulean Sky Blue (`#4E96C4`) cheatline main band.
pub(crate) const SKY_BLUE_RGB: Vec3 = Vec3::new(0.077, 0.305, 0.552);
/// NOAA Deep Navy Blue (`#15365C`) cheatline upper/lower pinstripes.
pub(crate) const NAVY_BLUE_RGB: Vec3 = Vec3::new(0.008, 0.037, 0.107);
/// Dielectric gloss jet black (nose C-band radome & aft/ventral LF belly radome).
pub(crate) const RADOME_BLACK_RGB: Vec3 = Vec3::new(0.009, 0.010, 0.012);
/// Matte black anti-glare strip ahead of cockpit windshield (`FS 37038`).
pub(crate) const ANTIGLARE_RGB: Vec3 = Vec3::new(0.015, 0.016, 0.018);
/// Satin silver-grey forward erosion cap on the LF belly radar radome.
pub(crate) const LF_SILVER_RGB: Vec3 = Vec3::new(0.33, 0.35, 0.37);
/// Insignia Red (`#C82528`) for barber-pole gust probes & warning markings.
pub(crate) const INSIGNIA_RED_RGB: Vec3 = Vec3::new(0.56, 0.020, 0.024);
/// Bare satin aluminum probe sensor tips.
pub(crate) const BARE_ALU_RGB: Vec3 = Vec3::new(0.73, 0.75, 0.77);
/// Weathered dark-grey rubber de-ice boots on every leading edge (`user_01`, `ext_01`).
pub(crate) const BOOT_RGB: Vec3 = Vec3::new(0.105, 0.105, 0.100);
/// Medium-dark slate non-slip overwing walkway mat (`roughness 0.78`, realistic vs gull grey).
pub(crate) const WALKWAY_RGB: Vec3 = Vec3::new(0.22, 0.23, 0.24);
/// Crisp charcoal border stripe framing the overwing walkways (`#35393C`).
const WALKWAY_BORDER_RGB: Vec3 = Vec3::new(0.042, 0.046, 0.050);
/// Half-width of the cheatline over its outer pinstripes, inches.
const CHEATLINE_HALF_IN: f32 = 5.5;
/// Blue-grey non-slip panel on the nacelle crown (`ext_09`).
const NACELLE_WALKWAY_RGB: Vec3 = Vec3::new(0.27, 0.31, 0.35);

/// Base paint result before markings, seams, and operational weathering.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BasePaint {
    pub(crate) albedo: Vec3,
    pub(crate) roughness: f32,
    pub(crate) metallic: f32,
    pub(crate) is_special_zone: bool,
}

impl BasePaint {
    const fn solid(albedo: Vec3, roughness: f32, metallic: f32) -> Self {
        Self {
            albedo,
            roughness,
            metallic,
            is_special_zone: false,
        }
    }

    const fn special(albedo: Vec3, roughness: f32, metallic: f32) -> Self {
        Self {
            albedo,
            roughness,
            metallic,
            is_special_zone: true,
        }
    }

    fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            albedo: self.albedo.lerp(other.albedo, t),
            roughness: self.roughness + (other.roughness - self.roughness) * t,
            metallic: self.metallic + (other.metallic - self.metallic) * t,
            is_special_zone: if t > 0.5 {
                other.is_special_zone
            } else {
                self.is_special_zone
            },
        }
    }
}

/// Evaluates the classic NOAA base scheme at `p` (normal `n`) on prim `path`.
pub(crate) fn evaluate(
    anchors: &Anchors,
    livery: Wp3dLivery,
    path: &str,
    p: Vec3,
    n: Vec3,
    footprint_in: f32,
) -> BasePaint {
    let fs = anchors.fs_in(p.y);
    let bl = anchors.bl_in(p.x);
    let wl = anchors.wl_in(p.z);
    let aa = footprint_in.max(0.05);
    let (white_r, grey_r) = match livery {
        Wp3dLivery::N43rf => (0.27, 0.33),
        Wp3dLivery::N42rf => (0.29, 0.35),
    };
    let white = BasePaint::solid(WHITE_RGB, white_r, 0.0);
    let grey = BasePaint::solid(GULL_GREY_RGB, grey_r, 0.04);

    if path.contains("NoseCband") {
        return nose_radome_paint(fs, aa);
    }
    if is_barber_probe(path, fs, bl, wl) {
        return evaluate_barber_probe(path, fs, bl, aa, white);
    }
    if is_lf_belly_radome(path, fs, bl, wl) {
        return evaluate_lf_radome(path, fs, wl, aa, grey);
    }
    if path.contains("/Nacelles/") || path.contains("/Powerplant/") || path.contains("Nacelle") {
        return evaluate_nacelle(fs, bl, n, aa, grey);
    }
    if path.contains("/Wing/") || path.contains("Flap") || path.contains("Aileron") {
        return evaluate_wing(anchors, p, bl, n, aa, grey);
    }
    if is_htail_part(path) {
        return evaluate_htail(anchors, p, bl, aa, grey);
    }
    if is_vtail_part(path) {
        return evaluate_vtail(fs, wl, aa, white);
    }
    if path.contains("Tdr") || path.contains("TDR") {
        return white;
    }
    if is_always_white_pod(path) {
        return white;
    }
    if path.contains("Gear/Doors") || path.contains("GearDoor") {
        return grey;
    }
    evaluate_fuselage([fs, bl, wl], aa, white, grey)
}

/// Returns the centre waterline (inches) of the NOAA cheatline at `fs_in`: level along the
/// cabin barrel, then a shallow rise that follows the upswept belly to the tail cone.
pub(crate) fn cheatline_center_wl(fs_in: f32) -> f32 {
    let u = ((fs_in - 1000.0) / 236.0).clamp(0.0, 1.0);
    143.7 + 7.4 * u * u
}

fn nose_radome_paint(fs: f32, aa: f32) -> BasePaint {
    let mut radome = BasePaint::special(RADOME_BLACK_RGB, 0.16, 0.02);
    let boot_seam = 1.0 - smooth(0.4, 0.4 + aa, (fs - 124.0).abs());
    radome.albedo = radome
        .albedo
        .lerp(Vec3::new(0.055, 0.058, 0.062), boot_seam * 0.45);
    radome.roughness += boot_seam * 0.20;
    radome
}

fn evaluate_fuselage(
    [fs, bl, wl]: [f32; 3],
    aa: f32,
    white: BasePaint,
    grey: BasePaint,
) -> BasePaint {
    if fs > 1238.0 {
        return white;
    }
    let mut paint = apply_cheatline_and_split(fs, bl, wl, aa, white, grey);
    let radome_end = nose_radome_joint_fs(wl);
    let in_radome = smooth(radome_end + aa, radome_end - aa, fs);
    if in_radome > 0.0 {
        paint = paint.lerp(nose_radome_paint(fs, aa), in_radome);
    }
    let antiglare = antiglare_mask(fs, wl, aa);
    if antiglare > 0.0 {
        paint = paint.lerp(BasePaint::special(ANTIGLARE_RGB, 0.78, 0.0), antiglare);
    }
    paint
}

/// Station of the slanted joint between the black nose radome and the painted hull: aft at the
/// chin, forward at the crown (`user_01`, `ext_08`).
fn nose_radome_joint_fs(wl: f32) -> f32 {
    interp_knots(
        &[
            (100.0, 176.5),
            (119.0, 173.5),
            (140.0, 169.4),
            (152.0, 166.4),
            (168.0, 165.6),
        ],
        wl,
    )
}

fn apply_cheatline_and_split(
    fs: f32,
    bl: f32,
    wl: f32,
    aa: f32,
    white: BasePaint,
    grey: BasePaint,
) -> BasePaint {
    let center = cheatline_center_wl(fs);
    // The whole stripe narrows to a quarter of its width at the tail cone joint.
    let scale = 1.0 - 0.75 * smooth(1140.0, 1236.0, fs);
    let dy = (wl - center) / scale;
    let edge = 0.5 * aa / scale;
    let grey_below = smooth(-CHEATLINE_HALF_IN + edge, -CHEATLINE_HALF_IN - edge, dy);
    let mut paint = white.lerp(grey, grey_below);

    // Pointed front end just behind the radome joint: two arcs meeting `11 in` ahead of the
    // full-width stripe (`ext_09` close-up).
    const POINT_LENGTH_IN: f32 = 11.0;
    let arc = (POINT_LENGTH_IN.powi(2) - CHEATLINE_HALF_IN.powi(2)) / (2.0 * CHEATLINE_HALF_IN);
    let ahead = (nose_radome_joint_fs(143.7) + 1.4 + POINT_LENGTH_IN - fs).max(0.0);
    let around = ahead.hypot(dy.abs() + arc) - arc;
    let active = smooth(4.0, 12.0, bl.abs());
    let band = |lo: f32, hi: f32| {
        smooth(lo - edge, lo + edge, around) * smooth(hi + edge, hi - edge, around)
    };
    let sky = smooth(3.35 + edge, 3.35 - edge, around) * active;
    paint = paint.lerp(BasePaint::solid(SKY_BLUE_RGB, 0.25, 0.0), sky);
    let gap = band(3.35, 4.40) * active;
    paint = paint.lerp(white, gap);
    let pin = band(4.40, CHEATLINE_HALF_IN) * active;
    paint.lerp(BasePaint::solid(NAVY_BLUE_RGB, 0.25, 0.0), pin)
}

/// Matte black anti-glare field ahead of the windshield. Its lower edge climbs from the radome
/// joint to end squarely at the main windshield pillar (`FS 202`, `ext_09` close-up).
fn antiglare_mask(fs: f32, wl: f32, aa: f32) -> f32 {
    if !(156.0..=206.0).contains(&fs) || wl < 150.0 {
        return 0.0;
    }
    let lower = interp_knots(
        &[
            (165.0, 160.2),
            (179.0, 163.8),
            (190.0, 167.2),
            (202.0, 169.2),
        ],
        fs,
    );
    let above = smooth(lower - 0.5 * aa, lower + 0.5 * aa, wl);
    let joint = nose_radome_joint_fs(wl);
    let ends = smooth(joint - aa, joint + aa, fs) * smooth(202.0 + 0.5 * aa, 202.0 - 0.5 * aa, fs);
    (above * ends).clamp(0.0, 1.0)
}

fn evaluate_lf_radome(path: &str, fs: f32, wl: f32, aa: f32, grey: BasePaint) -> BasePaint {
    let silver = BasePaint::special(LF_SILVER_RGB, 0.34, 0.35);
    let black = BasePaint::special(RADOME_BLACK_RGB, 0.16, 0.02);
    if path.contains("LfBellyCollar") {
        return grey;
    }
    if path.contains("LfBellyForwardCap") {
        return silver;
    }
    if path.contains("LfBellyAftShell") || path.contains("LfAftEquipmentBox") {
        return black;
    }
    let is_aft = smooth(352.0 - aa, 352.0 + aa, fs);
    let collar = smooth(78.0 - aa, 82.5 + aa, wl);
    silver.lerp(black, is_aft).lerp(grey, collar)
}

fn evaluate_barber_probe(path: &str, fs: f32, bl: f32, aa: f32, white: BasePaint) -> BasePaint {
    let red = BasePaint::solid(INSIGNIA_RED_RGB, 0.26, 0.0);
    if path.ends_with("BoomRed") {
        return red;
    }
    if path.ends_with("BoomWhite") || path.ends_with("Fairing") || path.ends_with("Pod") {
        return white;
    }
    let [nose_root, nose_tip, ..] = NOSE_GUST_PROBE_IN;
    let [wing_root, wing_tip, ..] = PORT_WINGTIP_PROBE_IN;
    let (tip_fs, root_fs) = if bl > -100.0 {
        (nose_tip, nose_root)
    } else {
        (wing_tip, wing_root)
    };
    if fs < tip_fs + 7.0 {
        return BasePaint::special(BARE_ALU_RGB, 0.24, 0.88);
    }
    if fs > root_fs {
        return white;
    }
    let phase = ((fs - tip_fs) / 5.0).fract();
    let edge = (aa / 5.0).clamp(0.01, 0.15);
    let red_band = smooth(0.50 - edge, 0.50 + edge, phase) * smooth(1.0, 1.0 - edge, phase);
    white.lerp(red, red_band)
}

fn evaluate_wing(
    anchors: &Anchors,
    p: Vec3,
    bl: f32,
    n: Vec3,
    aa: f32,
    grey: BasePaint,
) -> BasePaint {
    let mut paint = grey;
    let chord_frac = anchors.wing_chord_frac(p.x, p.y);
    let abs_bl = bl.abs();
    let in_span = smooth(66.0, 74.0, abs_bl) * smooth(592.0, 580.0, abs_bl);
    let le_mask = smooth(0.115 + aa * 0.004, 0.105 - aa * 0.004, chord_frac) * in_span;
    if le_mask > 0.0 {
        paint = paint.lerp(BasePaint::special(BOOT_RGB, 0.44, 0.0), le_mask);
    }
    if n.z > 0.45 && (0.28..=0.60).contains(&chord_frac) {
        let in_walk = (76.0..=156.0).contains(&abs_bl)
            || (218.0..=326.0).contains(&abs_bl)
            || (388.0..=536.0).contains(&abs_bl);
        if in_walk {
            let mat_mask = smooth(0.32, 0.34, chord_frac) * smooth(0.56, 0.54, chord_frac);
            let border = (smooth(0.305, 0.315, chord_frac) * smooth(0.330, 0.320, chord_frac))
                .max(smooth(0.545, 0.555, chord_frac) * smooth(0.570, 0.560, chord_frac));
            paint = paint.lerp(BasePaint::special(WALKWAY_RGB, 0.78, 0.0), mat_mask * 0.65);
            paint = paint.lerp(
                BasePaint::special(WALKWAY_BORDER_RGB, 0.75, 0.0),
                border * 0.85,
            );
        }
    }
    paint
}

fn evaluate_htail(anchors: &Anchors, p: Vec3, bl: f32, aa: f32, grey: BasePaint) -> BasePaint {
    let chord_frac = anchors.htail_chord_frac(p.x, p.y);
    let span = smooth(32.0, 42.0, bl.abs()) * smooth(254.0, 244.0, bl.abs());
    let le = smooth(0.11 + aa * 0.005, 0.095 - aa * 0.005, chord_frac) * span;
    if le <= 0.0 {
        return grey;
    }
    grey.lerp(BasePaint::special(BOOT_RGB, 0.44, 0.0), le)
}

/// Gloss white fin and dorsal fairing with the de-ice boot along the built leading edge.
fn evaluate_vtail(fs: f32, wl: f32, aa: f32, white: BasePaint) -> BasePaint {
    let behind_edge = fs - fin_leading_edge_fs(wl);
    let height = smooth(255.0, 259.0, wl) * smooth(410.0, 406.0, wl);
    let boot = smooth(4.2 + aa, 4.2 - aa, behind_edge) * height;
    white.lerp(BasePaint::special(BOOT_RGB, 0.44, 0.0), boot)
}

/// Gull-grey cowl, intake lips included, with the blue-grey non-slip panel along the crown.
fn evaluate_nacelle(fs: f32, bl: f32, n: Vec3, aa: f32, grey: BasePaint) -> BasePaint {
    let Some(spec) = NACELLE_SPECS
        .iter()
        .find(|spec| (bl - spec.bl_in).abs() <= 28.0)
    else {
        return grey;
    };
    let start = spec.prop_disk_fs_in + 56.0;
    let along =
        smooth(start - aa, start + aa, fs) * smooth(start + 108.0 + aa, start + 108.0 - aa, fs);
    let across = smooth(10.0 + aa, 10.0 - aa, (bl - spec.bl_in).abs());
    let mat = along * across * smooth(0.55, 0.70, n.z);
    grey.lerp(BasePaint::special(NACELLE_WALKWAY_RGB, 0.72, 0.0), mat)
}

fn is_barber_probe(path: &str, fs: f32, bl: f32, wl: f32) -> bool {
    if path.contains("Probe") || path.contains("Barber") || path.contains("Gust") {
        return true;
    }
    let [_, _, nose_bl, nose_wl] = NOSE_GUST_PROBE_IN;
    let [_, _, tip_bl, tip_wl] = PORT_WINGTIP_PROBE_IN;
    ((10.0..=160.0).contains(&fs) && (bl - nose_bl).abs() < 6.0 && (wl - nose_wl).abs() < 6.0)
        || ((408.0..=522.0).contains(&fs) && (bl - tip_bl).abs() < 8.0 && (wl - tip_wl).abs() < 8.0)
}

fn is_lf_belly_radome(path: &str, fs: f32, bl: f32, wl: f32) -> bool {
    if path.contains("LfBelly")
        || path.contains("LfAftEquipmentBox")
        || path.contains("LfRadome")
        || path.contains("BellyRadome")
    {
        return true;
    }
    (LF_RADOME_FS_IN.0 - 4.0..=LF_RADOME_FS_IN.1 + 4.0).contains(&fs)
        && bl.abs() <= LF_RADOME_HALF_WIDTH_IN + 3.0
        && (LF_RADOME_BOTTOM_WL_IN - 4.0..=83.0).contains(&wl)
}

fn is_htail_part(path: &str) -> bool {
    path.contains("Htail") || path.contains("Horizontal") || path.contains("Elevator")
}

fn is_vtail_part(path: &str) -> bool {
    path.contains("Vtail")
        || path.contains("Vertical")
        || path.contains("DorsalFin")
        || path.contains("Fin")
        || path.contains("Rudder")
}

fn is_always_white_pod(path: &str) -> bool {
    path.contains("Sfmr")
        || path.contains("CloudPhysics")
        || path.contains("Satcom")
        || path.contains("GpsDome")
        || path.contains("DorsalBlade")
}
