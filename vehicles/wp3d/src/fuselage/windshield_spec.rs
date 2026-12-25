//! Shared sculpted fuselage loft evaluator, five-pane wraparound cockpit windshield
//! pillar coordinates, eyebrow window apertures, and asymmetric cabin window contours.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3};

use crate::drawing::{INCH_M, WP3D_TDR_TIP_FS_IN, bl_to_x, fs_to_y, wl_to_z, z_to_wl};
use crate::stations::{
    FUSELAGE_STATIONS, FuselageStation, PORT_CABIN_WINDOWS, STARBOARD_CABIN_WINDOWS, WindowAperture,
};

/// Upper-white to lower-grey circumferential seam angle (`±0.57 * PI`, `WL ~135.5` on barrel).
pub(crate) const CHEATLINE_THETA: f32 = 0.57 * PI;
/// Upper boundary of the port/starboard cabin window strip (`±0.32 * PI`, `WL ~186` on barrel).
pub(crate) const WINDOW_BAND_TOP_THETA: f32 = 0.279 * PI;
/// Station of the nose radome's aft edge at `WL 130`, inches.
const NOSE_RADOME_AFT_FS: f32 = 169.5;
/// Aft lean of the radome's edge, inches of station per inch down. Fitted to the seam in four
/// photographs; it follows the pressure bulkhead canted from `FS 166` to `FS 180` (Sec 2.2.9).
const NOSE_RADOME_EDGE_LEAN: f32 = 0.34;
/// Station at the aft vertical post of the direct-vision cockpit windows.
pub(crate) const WINDSHIELD_AFT_FS: f32 = 240.0;
/// Station where the aft fuselage meets the Tail Doppler Radar (TDR) root collar.
pub(crate) const TDR_COLLAR_FS: f32 = 1240.0;
/// Ventral nose-gear wheel bay longitudinal limits `[fore_fs, aft_fs]`, inches.
pub(crate) const NOSE_BAY_FS_IN: (f32, f32) = (187.0, 272.0);
/// Ventral nose-gear wheel bay lateral half-width, inches: the open doors' hinge lines
/// fitted in `ext_04`, `ext_05` and `ext_06` (`+-2 in`, as the forward limit).
pub(crate) const NOSE_BAY_HALF_BL_IN: f32 = 18.0;

/// Station of the centre windshield pane's sill, inches.
const CENTRE_SILL_FS: f32 = 180.6;

/// One structural vertical post of the five-pane wraparound WP-3D cockpit windshield.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WindshieldPillar {
    /// Bottom sill `(fs_in, theta_rad)` on the sculpted fuselage skin.
    pub(crate) sill: (f32, f32),
    /// Top header `(fs_in, theta_rad)` on the sculpted fuselage skin.
    pub(crate) header: (f32, f32),
}

/// Six pillars (`P0..P5`, port-aft to starboard-aft) framing the five flat cockpit panes.
///
/// Pane corners were triangulated from `ext_02`, `ext_03`, `ext_04`, and `ext_06` (`+-2 in`).
pub(crate) const WINDSHIELD_PILLARS: [WindshieldPillar; 6] = [
    WindshieldPillar {
        sill: (WINDSHIELD_AFT_FS, -0.392 * PI),
        header: (WINDSHIELD_AFT_FS, -WINDOW_BAND_TOP_THETA),
    },
    WindshieldPillar {
        sill: (200.0, -0.3185 * PI),
        header: (212.2, -0.240 * PI),
    },
    WindshieldPillar {
        sill: (CENTRE_SILL_FS, -0.069 * PI),
        header: (193.0, -0.062 * PI),
    },
    WindshieldPillar {
        sill: (CENTRE_SILL_FS, 0.069 * PI),
        header: (193.0, 0.062 * PI),
    },
    WindshieldPillar {
        sill: (200.0, 0.3185 * PI),
        header: (212.2, 0.240 * PI),
    },
    WindshieldPillar {
        sill: (WINDSHIELD_AFT_FS, 0.392 * PI),
        header: (WINDSHIELD_AFT_FS, WINDOW_BAND_TOP_THETA),
    },
];

/// USD prim leaf names for the five wraparound cockpit windshield panes.
pub(crate) const WINDSHIELD_PANE_NAMES: [&str; 5] = [
    "WindshieldPortSide",
    "WindshieldPilotMain",
    "WindshieldCenter",
    "WindshieldCopilotMain",
    "WindshieldStbdSide",
];

/// Cockpit eyebrow window in `(fs_in, theta_rad)` space: narrow at the front, wide aft.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EyebrowSpec {
    /// USD glass prim leaf name.
    pub(crate) name: &'static str,
    /// Side sign (`-1.0` port, `+1.0` starboard).
    pub(crate) side: f32,
    /// Forward and aft fuselage station bounds `[fore_fs, aft_fs]`.
    pub(crate) fs_range: (f32, f32),
    /// Unsigned `(inner, outer)` circumferential angles at the forward edge.
    pub(crate) fore_theta: (f32, f32),
    /// Unsigned `(inner, outer)` circumferential angles at the aft edge.
    pub(crate) aft_theta: (f32, f32),
}

const fn eyebrow(name: &'static str, side: f32) -> EyebrowSpec {
    EyebrowSpec {
        name,
        side,
        fs_range: (216.8, 236.5),
        fore_theta: (0.180 * PI, 0.205 * PI),
        aft_theta: (0.157 * PI, 0.246 * PI),
    }
}

/// Port and starboard overhead cockpit eyebrow windows, triangulated from `ext_02..ext_04`.
pub(crate) const EYEBROW_SPECS: [EyebrowSpec; 2] =
    [eyebrow("EyebrowPort", -1.0), eyebrow("EyebrowStbd", 1.0)];

/// Station of the radome's aft edge at `wl_in`, inches: a flat cut leaning aft at the bottom.
pub(crate) fn nose_radome_edge_fs(wl_in: f32) -> f32 {
    NOSE_RADOME_AFT_FS + NOSE_RADOME_EDGE_LEAN * (130.0 - wl_in)
}

/// Station of the radome's aft edge on the skin at `theta`, inches.
pub(crate) fn nose_radome_aft_fs(theta: f32) -> f32 {
    (0..6).fold(NOSE_RADOME_AFT_FS, |fs, _| {
        nose_radome_edge_fs(z_to_wl(sculpted_fuselage_point(fs, theta).z))
    })
}

/// Interpolates `FUSELAGE_STATIONS` with a monotone cubic, so the hull has no crease there.
pub(crate) fn sculpted_fuselage_section(fs_in: f32) -> FuselageStation {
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
    for (idx, pair) in FUSELAGE_STATIONS.windows(2).enumerate() {
        if let &[a, b] = pair
            && fs_in >= a.fs_in
            && fs_in <= b.fs_in
        {
            let p0 = idx
                .checked_sub(1)
                .and_then(|k| FUSELAGE_STATIONS.get(k))
                .copied()
                .unwrap_or(a);
            let p3 = FUSELAGE_STATIONS
                .get(idx.wrapping_add(2))
                .copied()
                .unwrap_or(b);
            let t = ((fs_in - a.fs_in) / (b.fs_in - a.fs_in).max(1e-4)).clamp(0.0, 1.0);
            let mono = |v0: f32, v1: f32, v2: f32, v3: f32| {
                let d0 = (v1 - v0) / (a.fs_in - p0.fs_in).max(1.0);
                let d1 = (v2 - v1) / (b.fs_in - a.fs_in).max(1.0);
                let d2 = (v3 - v2) / (p3.fs_in - b.fs_in).max(1.0);
                let m1 = if d0 * d1 <= 0.0 { 0.0 } else { 0.5 * (d0 + d1) };
                let m2 = if d1 * d2 <= 0.0 { 0.0 } else { 0.5 * (d1 + d2) };
                let span = b.fs_in - a.fs_in;
                let t2 = t * t;
                let t3 = t2 * t;
                (2.0 * t3 - 3.0 * t2 + 1.0) * v1
                    + (t3 - 2.0 * t2 + t) * (m1 * span)
                    + (-2.0 * t3 + 3.0 * t2) * v2
                    + (t3 - t2) * (m2 * span)
            };
            return FuselageStation {
                fs_in,
                half_width_in: mono(
                    p0.half_width_in,
                    a.half_width_in,
                    b.half_width_in,
                    p3.half_width_in,
                )
                .max(0.0),
                upper_wl_in: mono(p0.upper_wl_in, a.upper_wl_in, b.upper_wl_in, p3.upper_wl_in),
                lower_wl_in: mono(p0.lower_wl_in, a.lower_wl_in, b.lower_wl_in, p3.lower_wl_in),
                center_wl_in: mono(
                    p0.center_wl_in,
                    a.center_wl_in,
                    b.center_wl_in,
                    p3.center_wl_in,
                ),
            };
        }
    }
    last
}

fn smooth_bump(x: f32, lo: f32, peak: f32, hi: f32) -> f32 {
    if x <= lo || x >= hi {
        return 0.0;
    }
    let u = if x < peak {
        (x - lo) / (peak - lo).max(1e-4)
    } else {
        (hi - x) / (hi - peak).max(1e-4)
    };
    u * u * (3.0 - 2.0 * u)
}

/// Length of skin ahead of the windshield sill that fairs into the flat panes, inches.
const SILL_FAIRING_IN: f32 = 20.0;
/// Length of skin aft of the windshield header that fairs into the flat panes, inches.
const HEADER_FAIRING_IN: f32 = 16.0;

/// Evaluates the sculpted WP-3D outer fuselage surface at `(fs_in, theta)` in model metres,
/// flattened where it meets the flat windshield panes.
pub(crate) fn sculpted_fuselage_point(fs_in: f32, theta: f32) -> Vec3 {
    round_fuselage_point(fs_in, theta) + windshield_flat_offset(fs_in, theta)
}

/// How far the skin is drawn in toward the straight pane edges beside the windshield.
fn windshield_flat_offset(fs_in: f32, theta: f32) -> Vec3 {
    let [.., last] = WINDSHIELD_PILLARS;
    if theta.abs() >= last.sill.1
        || !(CENTRE_SILL_FS - SILL_FAIRING_IN..=WINDSHIELD_AFT_FS + HEADER_FAIRING_IN)
            .contains(&fs_in)
    {
        return Vec3::ZERO;
    }
    let sill_fs = sill_fs_at_theta(theta);
    let header_fs = header_fs_at_theta(theta).max(sill_fs + 0.5);
    let fade = |distance: f32, over: f32| {
        let t = 1.0 - (distance / over).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    if fs_in <= sill_fs {
        chord_offset(theta, |p| p.sill) * fade(sill_fs - fs_in, SILL_FAIRING_IN)
    } else if fs_in >= header_fs {
        chord_offset(theta, |p| p.header) * fade(fs_in - header_fs, HEADER_FAIRING_IN)
    } else {
        let t = (fs_in - sill_fs) / (header_fs - sill_fs);
        chord_offset(theta, |p| p.sill).lerp(chord_offset(theta, |p| p.header), t)
    }
}

/// Offset from the round skin to the straight line between the two pillars either side of
/// `theta`, along the sill or header picked from each pillar.
fn chord_offset(theta: f32, pick: fn(WindshieldPillar) -> (f32, f32)) -> Vec3 {
    WINDSHIELD_PILLARS
        .windows(2)
        .find_map(|pair| {
            let &[a, b] = pair else { return None };
            let ((fs0, th0), (fs1, th1)) = (pick(a), pick(b));
            if !(th0..=th1).contains(&theta) {
                return None;
            }
            let t = (theta - th0) / (th1 - th0).max(1e-5);
            let chord = round_fuselage_point(fs0, th0).lerp(round_fuselage_point(fs1, th1), t);
            Some(chord - round_fuselage_point(fs0 + (fs1 - fs0) * t, theta))
        })
        .unwrap_or(Vec3::ZERO)
}

/// The fuselage surface before the windshield flats are drawn in.
fn round_fuselage_point(fs_in: f32, theta: f32) -> Vec3 {
    let st = sculpted_fuselage_section(fs_in);
    let (sin_t, cos_t) = theta.sin_cos();
    let roof_fullness = if cos_t > 0.0 {
        0.055 * smooth_bump(fs_in, 175.0, 210.0, 265.0) * (2.0 * sin_t * cos_t).powi(2)
    } else {
        0.0
    };
    let scale = 1.0 + roof_fullness;
    let bl_in = st.half_width_in * sin_t * scale;
    let rz = if cos_t >= 0.0 {
        st.upper_wl_in - st.center_wl_in
    } else {
        st.center_wl_in - st.lower_wl_in
    };
    let wl_in = st.center_wl_in + rz * cos_t * scale;
    Vec3::new(bl_to_x(bl_in), fs_to_y(fs_in), wl_to_z(wl_in))
}

/// Evaluates a smooth analytical outward surface normal on the sculpted fuselage.
pub(crate) fn sculpted_fuselage_normal(fs_in: f32, theta: f32) -> Vec3 {
    let dfs = 0.25_f32;
    let dth = 0.005_f32;
    let p_fwd = sculpted_fuselage_point((fs_in - dfs).max(105.05), theta);
    let p_aft = sculpted_fuselage_point((fs_in + dfs).min(WP3D_TDR_TIP_FS_IN - 0.05), theta);
    let p_lo = sculpted_fuselage_point(fs_in, theta - dth);
    let p_hi = sculpted_fuselage_point(fs_in, theta + dth);
    let t_aft = p_aft - p_fwd;
    let t_th = p_hi - p_lo;
    let n = t_aft.cross(t_th);
    let st = sculpted_fuselage_section(fs_in);
    let centre = Vec3::new(0.0, fs_to_y(fs_in), wl_to_z(st.center_wl_in));
    let radial = sculpted_fuselage_point(fs_in, theta) - centre;
    if n.dot(radial) < 0.0 {
        (-n).normalize_or(Vec3::Z)
    } else {
        n.normalize_or(Vec3::Z)
    }
}

/// Evaluates the 3D sill and header endpoints of a windshield pillar on the fuselage skin.
pub(crate) fn pillar_endpoints(p: WindshieldPillar) -> (Vec3, Vec3) {
    (
        sculpted_fuselage_point(p.sill.0, p.sill.1),
        sculpted_fuselage_point(p.header.0, p.header.1),
    )
}

/// Sill and header ends of all six windshield pillars, port to starboard.
pub(crate) fn windshield_pillar_ends() -> [(Vec3, Vec3); 6] {
    WINDSHIELD_PILLARS.map(pillar_endpoints)
}

/// Interpolates the windshield sill `(fs_in)` along the five-segment sill polyline for `theta`.
pub(crate) fn sill_fs_at_theta(theta: f32) -> f32 {
    interp_polyline_fs(theta, |p| p.sill)
}

/// Interpolates the windshield header `(fs_in)` along the five-segment header polyline for `theta`.
pub(crate) fn header_fs_at_theta(theta: f32) -> f32 {
    interp_polyline_fs(theta, |p| p.header)
}

fn interp_polyline_fs(theta: f32, pick: fn(WindshieldPillar) -> (f32, f32)) -> f32 {
    let [first_pillar, .., last_pillar] = WINDSHIELD_PILLARS;
    let first = pick(first_pillar);
    if theta <= first.1 {
        return first.0;
    }
    for pair in WINDSHIELD_PILLARS.windows(2) {
        if let &[a, b] = pair {
            let (fs0, th0) = pick(a);
            let (fs1, th1) = pick(b);
            if theta >= th0 && theta <= th1 {
                let t = ((theta - th0) / (th1 - th0).max(1e-5)).clamp(0.0, 1.0);
                return fs0 + (fs1 - fs0) * t;
            }
        }
    }
    pick(last_pillar).0
}

/// Converts a cabin window waterline `wl_in` on `side` (`-1` port, `+1` stbd) to `theta`.
pub(crate) fn fuselage_theta_for_wl(fs_in: f32, wl_in: f32, side: f32) -> f32 {
    let st = sculpted_fuselage_section(fs_in);
    let rz = if wl_in >= st.center_wl_in {
        (st.upper_wl_in - st.center_wl_in).max(1.0)
    } else {
        (st.center_wl_in - st.lower_wl_in).max(1.0)
    };
    let cos_t = ((wl_in - st.center_wl_in) / rz).clamp(-0.98, 0.98);
    side.signum() * cos_t.acos()
}

fn rounded_rect_point(angle: f32, hw: f32, hh: f32) -> (f32, f32) {
    let (s, c) = angle.sin_cos();
    let sx = if c >= 0.0 { 1.0 } else { -1.0 };
    let sy = if s >= 0.0 { 1.0 } else { -1.0 };
    (sx * hw * c.abs().powf(0.55), sy * hh * s.abs().powf(0.55))
}

/// Generates the 2D `(fs_in, theta_rad)` contour loop for a cabin window aperture.
pub(crate) fn cabin_window_loop(w: WindowAperture, side: f32, inset_in: f32) -> Vec<Vec2> {
    let half_w = (0.5 * w.width_in - inset_in).max(1.0);
    let half_h = (0.5 * w.height_in - inset_in).max(1.0);
    let steps = if w.oval { 56_usize } else { 32_usize };
    (0..steps)
        .map(|i| {
            let a = TAU * i as f32 / steps as f32;
            let (dfs, dwl) = if w.oval {
                (half_w * a.cos(), half_h * a.sin())
            } else {
                rounded_rect_point(a, half_w, half_h)
            };
            let fs = w.fs_in + dfs;
            let th = fuselage_theta_for_wl(fs, w.wl_in + dwl, side);
            Vec2::new(fs, th)
        })
        .collect()
}

/// Generates the 2D `(fs_in, theta_rad)` contour loop for a cockpit eyebrow window.
pub(crate) fn eyebrow_window_loop(spec: EyebrowSpec, inset_fs: f32, inset_th: f32) -> Vec<Vec2> {
    let steps = 28_usize;
    let (fs0, fs1) = (spec.fs_range.0 + inset_fs, spec.fs_range.1 - inset_fs);
    let mix = |(a, b): (f32, f32), t: f32| a + (b - a) * t;
    (0..steps)
        .map(|i| {
            let a = TAU * i as f32 / steps as f32;
            let (u_fs, u_th) = rounded_rect_point(a, 1.0, 1.0);
            let t = 0.5 * (u_fs + 1.0);
            let inner = mix((spec.fore_theta.0, spec.aft_theta.0), t) + inset_th;
            let outer = mix((spec.fore_theta.1, spec.aft_theta.1), t) - inset_th;
            let th = mix((inner, outer), 0.5 * (u_th + 1.0));
            Vec2::new(mix((fs0, fs1), t), spec.side * th)
        })
        .collect()
}

/// Returns the cabin window slice for `side` (`-1.0` port, `+1.0` starboard).
pub(crate) fn side_windows(side: f32) -> &'static [WindowAperture] {
    if side < 0.0 {
        PORT_CABIN_WINDOWS
    } else {
        STARBOARD_CABIN_WINDOWS
    }
}

/// Returns the fuselage station half-width in metres at `(fs_in, wl_in)`.
pub(crate) fn fuselage_half_width_m(fs_in: f32, wl_in: f32) -> f32 {
    let th = fuselage_theta_for_wl(fs_in, wl_in, 1.0);
    sculpted_fuselage_point(fs_in, th).x.abs()
}

/// Returns the circumferential `theta` corresponding to a given `bl_in` on the lower belly.
pub(crate) fn belly_theta_for_bl(fs_in: f32, bl_in: f32) -> f32 {
    let st = sculpted_fuselage_section(fs_in);
    let sin_t = (bl_in / st.half_width_in.max(1.0)).clamp(-0.98, 0.98);
    let a = sin_t.asin();
    if a >= 0.0 { PI - a } else { -PI - a }
}

/// Inches to metres helper alias for concise local expressions.
pub(crate) const fn in_m(inches: f32) -> f32 {
    inches * INCH_M
}
