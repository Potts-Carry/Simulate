//! Locked WP-3D Orion engineering station tables, smooth parametric airframe queries,
//! asymmetric window apertures, nacelle definitions, and classic NOAA PBR materials.

mod tables;
mod windows;

use glam::{Vec2, Vec3};

pub use tables::{
    DORSAL_FIN_PROFILE, FUSELAGE_STATIONS, FuselageStation, NACELLE_SPECS, NacelleSpec,
};
pub use windows::{PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS, WindowAperture};

use crate::drawing::{
    AILERON_INBOARD_BL_IN, ELEVATOR_HINGE_FS_IN, FIN_CAP_STATIC_HEIGHT_IN, FLAP_INBOARD_BL_IN,
    HTAIL_DIHEDRAL_DEG, HTAIL_ROOT_CHORD_IN, HTAIL_ROOT_WL_IN, HTAIL_SPAN_IN, HTAIL_TIP_CHORD_IN,
    INCH_M, PROP_DIAMETER_IN, SPAN_AERO_IN, SPAN_TIP_TO_TIP_IN, VTAIL_67C_FS_IN, VTAIL_CAP_WL_IN,
    VTAIL_ROOT_CHORD_IN, VTAIL_ROOT_WL_IN, VTAIL_TIP_CHORD_IN, VTAIL_TIP_THEO_WL_IN,
    WING_25C_WL_CL_IN, WING_DIHEDRAL_BREAK_BL_IN, WING_FWD_SPAR_FS_IN, WING_OUTER_DIHEDRAL_DEG,
    WING_ROOT_CHORD_IN, WING_ROOT_INCIDENCE_DEG, WING_TIP_CHORD_IN, WING_TIP_INCIDENCE_DEG,
    WP3D_HULL_LENGTH_IN, bl_to_x, fs_to_y, wl_to_z, x_to_bl, y_to_fs, z_to_wl,
};
use crate::mesh::{Wp3dMaterial, glass, mat};

/// Overall wingspan tip-to-tip (`99 ft 8 in`), metres.
pub const OVERALL_SPAN_M: f32 = SPAN_TIP_TO_TIP_IN * INCH_M;
/// Wing semi-span (`49 ft 10 in`), metres.
pub const SEMI_SPAN_M: f32 = 0.5 * OVERALL_SPAN_M;
/// Aerodynamic wing semi-span (`49 ft 6 in`), metres.
pub const AERO_SEMI_SPAN_M: f32 = 0.5 * SPAN_AERO_IN * INCH_M;
/// WP-3D overall airframe hull length (nose radome to TDR cone tip), metres.
pub const OVERALL_LENGTH_M: f32 = WP3D_HULL_LENGTH_IN * INCH_M;
/// Overall static height to vertical fin cap (`33 ft 8.5 in`), metres.
pub const OVERALL_HEIGHT_M: f32 = FIN_CAP_STATIC_HEIGHT_IN * INCH_M;
/// Nominal wing planform area (`1,300 sq ft`), square metres.
pub const WING_AREA_M2: f32 = 120.774;
/// Hamilton Standard `54H60-77` propeller radius (`6.75 ft`), metres.
pub const PROP_RADIUS_M: f32 = 0.5 * PROP_DIAMETER_IN * INCH_M;
/// Flap inboard spanwise station, metres.
pub const FLAP_INBOARD_X_M: f32 = bl_to_x(FLAP_INBOARD_BL_IN);
/// Aileron inboard hinge / flap outboard boundary, metres.
pub const AILERON_INBOARD_X_M: f32 = bl_to_x(AILERON_INBOARD_BL_IN);

/// Linearly interpolates the WP-3D fuselage section at `fs_in`.
#[must_use]
pub fn interpolate_fuselage(fs_in: f32) -> FuselageStation {
    let first = FUSELAGE_STATIONS
        .first()
        .copied()
        .unwrap_or(FuselageStation {
            fs_in: 105.0,
            half_width_in: 0.0,
            upper_wl_in: 134.0,
            lower_wl_in: 134.0,
            center_wl_in: 134.0,
        });
    let last = FUSELAGE_STATIONS.last().copied().unwrap_or(first);
    if fs_in <= first.fs_in {
        return first;
    }
    if fs_in >= last.fs_in {
        return last;
    }
    for pair in FUSELAGE_STATIONS.windows(2) {
        if let &[a, b] = pair
            && fs_in >= a.fs_in
            && fs_in <= b.fs_in
        {
            let span = (b.fs_in - a.fs_in).max(1e-4);
            let t = ((fs_in - a.fs_in) / span).clamp(0.0, 1.0);
            let lerp = |u: f32, v: f32| u + (v - u) * t;
            return FuselageStation {
                fs_in,
                half_width_in: lerp(a.half_width_in, b.half_width_in),
                upper_wl_in: lerp(a.upper_wl_in, b.upper_wl_in),
                lower_wl_in: lerp(a.lower_wl_in, b.lower_wl_in),
                center_wl_in: lerp(a.center_wl_in, b.center_wl_in),
            };
        }
    }
    last
}

/// Evaluates a point on the WP-3D fuselage outer mould line at `fs_in` and azimuth `theta`
/// (`theta = 0` top crown `+Z`, `PI/2` starboard `+X`, `PI` belly `-Z`, `-PI/2` port `-X`).
#[must_use]
pub fn fuselage_point(fs_in: f32, theta: f32) -> Vec3 {
    let st = interpolate_fuselage(fs_in);
    let (sin_t, cos_t) = theta.sin_cos();
    let bl_in = st.half_width_in * sin_t;
    let rz = if cos_t >= 0.0 {
        st.upper_wl_in - st.center_wl_in
    } else {
        st.center_wl_in - st.lower_wl_in
    };
    let wl_in = st.center_wl_in + rz * cos_t;
    Vec3::new(bl_to_x(bl_in), fs_to_y(fs_in), wl_to_z(wl_in))
}

/// Wing station query at spanwise coordinate `x_m` (`+` starboard, `-` port):
/// returns `(le_y_m, te_y_m, z_25c_m, incidence_rad, thickness_ratio)`.
#[must_use]
pub fn wing_station(x_m: f32) -> (f32, f32, f32, f32, f32) {
    let bl = x_to_bl(x_m.abs());
    let half_aero_in = 0.5 * SPAN_AERO_IN;
    let t = (bl / half_aero_in).clamp(0.0, 1.0);
    let mut chord_in = WING_ROOT_CHORD_IN + (WING_TIP_CHORD_IN - WING_ROOT_CHORD_IN) * t;
    if bl > half_aero_in {
        let cap_t =
            ((bl - half_aero_in) / (0.5 * SPAN_TIP_TO_TIP_IN - half_aero_in)).clamp(0.0, 1.0);
        chord_in *= (1.0 - cap_t * cap_t).max(0.05).sqrt();
    }
    let le_fs = WING_FWD_SPAR_FS_IN - 0.15 * chord_in;
    let te_fs = WING_FWD_SPAR_FS_IN + 0.85 * chord_in;
    let dihedral_rise_in =
        (bl - WING_DIHEDRAL_BREAK_BL_IN).max(0.0) * WING_OUTER_DIHEDRAL_DEG.to_radians().tan();
    let wl_25c = WING_25C_WL_CL_IN + dihedral_rise_in;
    let inc_deg = WING_ROOT_INCIDENCE_DEG + (WING_TIP_INCIDENCE_DEG - WING_ROOT_INCIDENCE_DEG) * t;
    let thick = 0.14 - 0.02 * t;
    (
        fs_to_y(le_fs),
        fs_to_y(te_fs),
        wl_to_z(wl_25c),
        inc_deg.to_radians(),
        thick,
    )
}

/// Evaluates a point on the `NACA 0014-1.10 -> 0012-1.10` wing surface at span `x_m`
/// and chord fraction `u in [0, 1]`.
#[must_use]
pub fn wing_surface_point(x_m: f32, u: f32, upper: bool) -> Vec3 {
    let (le_y, te_y, z_25c, inc_rad, thick_ratio) = wing_station(x_m);
    let u = u.clamp(0.0, 1.0);
    let chord = (le_y - te_y).max(1e-4);
    let half_t = naca_sym_half_thickness(u, thick_ratio) * chord;
    let dx_c = (0.25 - u) * chord;
    let (sin_i, cos_i) = inc_rad.sin_cos();
    let side = if upper { 1.0 } else { -1.0 };
    let y_25c = le_y - 0.25 * chord;
    let y = y_25c + dx_c * cos_i + side * half_t * sin_i;
    let z = z_25c + dx_c * sin_i + side * half_t * cos_i;
    Vec3::new(x_m, y, z)
}

/// Horizontal tail station query at spanwise coordinate `x_m`:
/// returns `(le_y_m, te_y_m, z_m, thickness_ratio)`.
#[must_use]
pub fn htail_station(x_m: f32) -> (f32, f32, f32, f32) {
    let bl = x_to_bl(x_m.abs());
    let half_span_in = 0.5 * HTAIL_SPAN_IN;
    let t = (bl / half_span_in).clamp(0.0, 1.0);
    let chord_in = HTAIL_ROOT_CHORD_IN + (HTAIL_TIP_CHORD_IN - HTAIL_ROOT_CHORD_IN) * t;
    let le_fs = ELEVATOR_HINGE_FS_IN - 0.70 * chord_in;
    let te_fs = ELEVATOR_HINGE_FS_IN + 0.30 * chord_in;
    let wl = HTAIL_ROOT_WL_IN + bl * HTAIL_DIHEDRAL_DEG.to_radians().tan();
    (fs_to_y(le_fs), fs_to_y(te_fs), wl_to_z(wl), 0.11)
}

/// Evaluates a point on the inverted `NACA 23011` horizontal tail surface at `x_m`, `u in [0, 1]`.
#[must_use]
pub fn htail_surface_point(x_m: f32, u: f32, upper: bool) -> Vec3 {
    let (le_y, te_y, z_ref, thick_ratio) = htail_station(x_m);
    let u = u.clamp(0.0, 1.0);
    let chord = (le_y - te_y).max(1e-4);
    let camber = -0.018 * (4.0 * u * (1.0 - u));
    let half_t = naca_sym_half_thickness(u, thick_ratio);
    let side = if upper { 1.0 } else { -1.0 };
    Vec3::new(
        x_m,
        le_y - u * chord,
        z_ref + (camber + side * half_t) * chord,
    )
}

/// Vertical tail station query at model height `z_m`:
/// returns `(le_y_m, te_y_m, thickness_ratio)`.
#[must_use]
pub fn vtail_station(z_m: f32) -> (f32, f32, f32) {
    let wl = z_to_wl(z_m).clamp(VTAIL_ROOT_WL_IN, VTAIL_CAP_WL_IN);
    let t = ((wl - VTAIL_ROOT_WL_IN) / (VTAIL_TIP_THEO_WL_IN - VTAIL_ROOT_WL_IN)).clamp(0.0, 1.0);
    let chord_in = VTAIL_ROOT_CHORD_IN + (VTAIL_TIP_CHORD_IN - VTAIL_ROOT_CHORD_IN) * t;
    let le_fs = VTAIL_67C_FS_IN - 0.67 * chord_in + tip_round_in(wl, 394.0, 13.0);
    let te_fs = VTAIL_67C_FS_IN + 0.33 * chord_in - tip_round_in(wl, 372.0, 38.0);
    (fs_to_y(le_fs), fs_to_y(te_fs), 0.12)
}

/// Inset of the rounded fin tip at `wl`: a quarter-ellipse starting at `start_wl` and reaching
/// `reach_in` at the cap apex (outline traced in `user_01` and `ext_14`).
fn tip_round_in(wl: f32, start_wl: f32, reach_in: f32) -> f32 {
    let t = ((wl - start_wl) / (VTAIL_CAP_WL_IN - start_wl)).clamp(0.0, 1.0);
    reach_in * (1.0 - (1.0 - t * t).max(0.0).sqrt())
}

/// Evaluates a point on the `NACA 0012-1.10` vertical tail surface at height `z_m`, `u in [0, 1]`,
/// `side` (`+1.0` starboard, `-1.0` port).
#[must_use]
pub fn vtail_surface_point(z_m: f32, u: f32, side: f32) -> Vec3 {
    let (le_y, te_y, thick_ratio) = vtail_station(z_m);
    let u = u.clamp(0.0, 1.0);
    let chord = (le_y - te_y).max(1e-4);
    let half_t = naca_sym_half_thickness(u, thick_ratio) * chord;
    Vec3::new(side.signum() * half_t, le_y - u * chord, z_m)
}

/// Point `[fs_in, wl_in]` at `t in [0, 1]` along the smoothed dorsal leading-edge curve.
#[must_use]
pub fn dorsal_curve(t: f32) -> [f32; 2] {
    let spans = DORSAL_FIN_PROFILE.len().saturating_sub(1);
    let at = t.clamp(0.0, 1.0) * spans as f32;
    let index = (at.floor() as usize).min(spans.saturating_sub(1));
    let knot = |k: usize| {
        let clamped = k.min(spans);
        Vec2::from(DORSAL_FIN_PROFILE.get(clamped).copied().unwrap_or([0.0; 2]))
    };
    let (a, b) = (knot(index), knot(index.wrapping_add(1)));
    let before = if index == 0 {
        a * 2.0 - b
    } else {
        knot(index.wrapping_sub(1))
    };
    let after = if index.wrapping_add(2) > spans {
        b * 2.0 - a
    } else {
        knot(index.wrapping_add(2))
    };
    let s = at - index as f32;
    let (m0, m1) = ((b - before) * 0.5, (after - a) * 0.5);
    let (s2, s3) = (s * s, s * s * s);
    (a * (2.0 * s3 - 3.0 * s2 + 1.0)
        + m0 * (s3 - 2.0 * s2 + s)
        + b * (3.0 * s2 - 2.0 * s3)
        + m1 * (s3 - s2))
        .to_array()
}

/// As-built fin leading edge station (inches) at `wl_in`: the dorsal curve below its tangent
/// with the straight NASA taper, and the taper above it.
#[must_use]
pub fn fin_leading_edge_fs(wl_in: f32) -> f32 {
    let (le_y, ..) = vtail_station(wl_to_z(wl_in));
    let straight = y_to_fs(le_y);
    let [root_fs, root_wl] = dorsal_curve(0.0);
    let [_, tangent_wl] = dorsal_curve(1.0);
    if wl_in <= root_wl {
        return root_fs.min(straight);
    }
    if wl_in >= tangent_wl {
        return straight;
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..20 {
        let mid = 0.5 * (lo + hi);
        if dorsal_curve(mid)[1] < wl_in {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let [fs, _] = dorsal_curve(0.5 * (lo + hi));
    fs.min(straight)
}

fn naca_sym_half_thickness(u: f32, thickness_ratio: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    5.0 * thickness_ratio
        * (0.2969 * u.sqrt() - 0.1260 * u - 0.3516 * u * u + 0.2843 * u.powi(3)
            - 0.1015 * u.powi(4))
}

// --- Classic NOAA Livery & Interior Linear PBR Material Palette ---

/// FED-STD-595 17875 Insignia Gloss White (upper fuselage, fin, TDR radome).
pub(crate) const NOAA_WHITE: Wp3dMaterial = mat([0.89, 0.90, 0.87], 0.0, 0.24);
/// FED-STD-595 16440 Gloss Light Gull Grey (lower hull, wings, nacelles, tail underside).
pub(crate) const NOAA_GULL_GREY: Wp3dMaterial = mat([0.48, 0.50, 0.48], 0.04, 0.28);
/// NOAA Deep Navy Blue pinstripe and emblem sky (`#15365C`).
pub(crate) const NOAA_NAVY_BLUE: Wp3dMaterial = mat([0.008, 0.037, 0.107], 0.0, 0.24);
/// Gloss dielectric black (nose C-band radome and aft/ventral LF belly radome).
pub(crate) const RADOME_GLOSS_BLACK: Wp3dMaterial = mat([0.006, 0.007, 0.008], 0.02, 0.16);
/// Weathered dark-grey leading-edge de-ice boots on the wing, tailplane, and fin (`user_01`).
pub(crate) const DEICE_BOOT_GREY: Wp3dMaterial = mat([0.105, 0.105, 0.100], 0.05, 0.42);
/// Matte black anti-glare strip ahead of windshields (`FS 37038`).
pub(crate) const ANTIGLARE_MATTE_BLACK: Wp3dMaterial = mat([0.012, 0.013, 0.015], 0.0, 0.78);
/// Satin silver-grey forward erosion cap of the two-tone LF belly radome.
pub(crate) const LF_SILVER_CAP: Wp3dMaterial = mat([0.32, 0.34, 0.36], 0.35, 0.35);
/// Insignia red (`#C82528`) for barber-pole gust probes and propeller tips.
pub(crate) const GUST_PROBE_RED: Wp3dMaterial = mat([0.578, 0.019, 0.022], 0.0, 0.26);
/// Orange-yellow rescue arrows and door interior safety trim.
pub(crate) const RESCUE_YELLOW: Wp3dMaterial = mat([0.768, 0.386, 0.018], 0.0, 0.32);
/// Bare satin anodized aluminum (wing leading edges, probe tips, tracks, door fittings).
pub(crate) const BARE_ALUMINUM: Wp3dMaterial = mat([0.74, 0.76, 0.78], 0.88, 0.26);
/// Heat-blued stainless/Inconel T56-A-14 overwing jet exhaust tailpipes.
pub(crate) const INCONEL_EXHAUST: Wp3dMaterial = mat([0.24, 0.22, 0.21], 0.82, 0.42);
/// Matte black neoprene propeller de-ice boots & spinners.
pub(crate) const PROP_BOOT_BLACK: Wp3dMaterial = mat([0.014, 0.015, 0.017], 0.02, 0.62);
/// Light aircraft grey outer Hamilton Standard `54H60-77` paddle blades.
pub(crate) const PROP_BLADE_GREY: Wp3dMaterial = mat([0.62, 0.64, 0.63], 0.35, 0.32);
/// Tyre rubber (`40x14` mains and `28x7.7` dual nose tyres).
pub(crate) const TYRE_RUBBER: Wp3dMaterial = mat([0.020, 0.020, 0.022], 0.0, 0.85);
/// Gloss white wheel hubs and landing-gear oleo struts.
pub(crate) const GEAR_STRUT_WHITE: Wp3dMaterial = mat([0.85, 0.86, 0.84], 0.05, 0.28);
/// Matte dark charcoal flight-deck main instrument panel & glare shield.
pub(crate) const COCKPIT_PANEL_CHARCOAL: Wp3dMaterial = mat([0.028, 0.030, 0.033], 0.12, 0.68);
/// Medium gull grey center pedestal & flight-deck castings.
pub(crate) const PEDESTAL_GREY: Wp3dMaterial = mat([0.22, 0.24, 0.25], 0.18, 0.56);
/// Cream/off-white quilted acoustic-thermal mission cabin blankets (`#E6E1D3`).
pub(crate) const CABIN_QUILT_CREAM: Wp3dMaterial = mat([0.79, 0.75, 0.65], 0.0, 0.82);
/// Hardman flight-deck crew seat woven grey upholstery (`cockpit_01`).
pub(crate) const CREW_SEAT_GREY: Wp3dMaterial = mat([0.24, 0.26, 0.25], 0.0, 0.84);
/// Exterior cockpit windscreen, eyebrow, bubble dome, and cabin porthole glass.
pub(crate) const CABIN_GLASS_MAT: Wp3dMaterial = glass([0.78, 0.88, 0.94], 0.06, 0.22);
