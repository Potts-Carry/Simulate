//! Crisp analytic vector emblems, national flags, NOAA meatball, Hurricane
//! Hunter character door badges (`Miss Piggy` / `Kermit`), aft port mission
//! flags & hurricane tally grid, and safety stencils for `Wp3dSkin`.

use glam::{Vec2, Vec3};

use super::Wp3dLivery;
use super::glyphs::Lettering;
use super::noise::{fair_knots, smooth};
use super::scheme::{INSIGNIA_RED_RGB, NAVY_BLUE_RGB, SKY_BLUE_RGB, WHITE_RGB};

/// Flag union deep navy (`#14244A` approx linear).
const FLAG_BLUE_RGB: Vec3 = Vec3::new(0.007, 0.022, 0.088);
/// Flag stripe red (`#B22234` approx linear).
const FLAG_RED_RGB: Vec3 = Vec3::new(0.45, 0.017, 0.033);
/// Rescue orange-yellow (`#E3A724` linear).
pub(crate) const RESCUE_YELLOW_RGB: Vec3 = Vec3::new(0.768, 0.386, 0.018);
/// Gloss black lettering ink (`#141618` linear).
pub(crate) const INK_BLACK_RGB: Vec3 = Vec3::new(0.010, 0.011, 0.013);

/// Linear colour + coverage pair returned by a vector emblem evaluator.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InkPaint {
    pub(crate) colour: Vec3,
    pub(crate) cover: f32,
}

/// Evaluates a 50-star US flag in local reading coordinates `at` (inches from
/// centre, `+x` viewer-right, `+y` up). When `union_on_left` is `true` (port
/// side), the blue canton sits at top-left; when `false` (starboard side), it
/// sits at top-right so the union ALWAYS faces FORWARD toward the nose.
pub(crate) fn us_flag(
    at: Vec2,
    width_in: f32,
    height_in: f32,
    union_on_left: bool,
    aa: f32,
) -> Option<InkPaint> {
    let half = Vec2::new(width_in * 0.5, height_in * 0.5);
    let box_d = box_sdf(at, half);
    let cover = 1.0 - smooth(-0.5 * aa, 0.5 * aa, box_d);
    if cover <= 0.0 {
        return None;
    }
    let u = ((at.x + half.x) / width_in).clamp(0.0, 1.0);
    let v = ((at.y + half.y) / height_in).clamp(0.0, 1.0);
    // `hoist_u` = 0 at the forward/hoist edge, 1 at the trailing/fly edge.
    let hoist_u = if union_on_left { u } else { 1.0 - u };

    // 13 alternating stripes (top stripe v=1 is red, bottom stripe v=0 is red).
    let stripe_in = height_in / 13.0;
    let from_red_mid = (v * 13.0 - 0.5).rem_euclid(2.0);
    let past_red = (from_red_mid.min(2.0 - from_red_mid) - 0.5) * stripe_in;
    let white = smooth(-0.5 * aa, 0.5 * aa, past_red);
    let mut colour = FLAG_RED_RGB.lerp(WHITE_RGB, white);

    // Union canton covers forward 40% width and upper 7 stripes (v >= 6/13).
    let canton_u = 0.40_f32;
    let canton_v = 6.0 / 13.0;
    let in_canton = smooth(canton_u + aa / width_in, canton_u - aa / width_in, hoist_u)
        * smooth(canton_v - aa / height_in, canton_v + aa / height_in, v);
    if in_canton > 0.0 {
        let cu = (hoist_u / canton_u).clamp(0.0, 1.0);
        let cv = ((v - canton_v) / (1.0 - canton_v)).clamp(0.0, 1.0);
        let star = flag_canton_stars(cu, cv, aa / (height_in * (1.0 - canton_v)));
        let canton_col = FLAG_BLUE_RGB.lerp(WHITE_RGB, star);
        colour = colour.lerp(canton_col, in_canton);
    }
    Some(InkPaint { colour, cover })
}

/// 50-star staggered 9-row grid (5 rows of 6 + 4 rows of 5) inside `[0, 1]^2`.
fn flag_canton_stars(cu: f32, cv: f32, aa_norm: f32) -> f32 {
    let row_f = cv * 9.0;
    let row = (row_f.floor() as i32).clamp(0, 8);
    let ry = row_f - (row as f32 + 0.5);
    let is_even = row % 2 == 0;
    let cols = if is_even { 6.0 } else { 5.0 };
    let u_scaled = if is_even {
        cu * cols
    } else {
        (cu - 0.5 / 6.0) * 6.0
    };
    let col = u_scaled.floor();
    if !is_even && !(0.0..5.0).contains(&col) {
        return 0.0;
    }
    let rx = u_scaled - (col + 0.5);
    let dist = (rx / cols).hypot(ry / 9.0);
    let radius = 0.030_f32;
    let edge = (aa_norm * 0.35).clamp(0.006, 0.016);
    1.0 - smooth(radius - edge, radius + edge, dist)
}

/// Lower edge of the emblem's navy field, a bell with a rounded point (`ext_09` fin close-up,
/// unit disc coordinates).
const NAVY_EDGE: &[(f32, f32)] = &[
    (-1.0, 0.86),
    (-0.78, 0.60),
    (-0.61, 0.43),
    (-0.42, 0.19),
    (-0.24, -0.01),
    (-0.08, -0.13),
    (0.07, -0.17),
    (0.21, -0.12),
    (0.36, 0.02),
    (0.50, 0.20),
    (0.64, 0.41),
    (0.80, 0.62),
    (1.0, 0.90),
];
/// Upper edge of the emblem's light-blue field below the gull.
const SEA_EDGE: &[(f32, f32)] = &[
    (-1.0, 0.24),
    (-0.84, 0.10),
    (-0.68, -0.02),
    (-0.45, -0.18),
    (-0.25, -0.26),
    (-0.08, -0.29),
    (0.20, -0.28),
    (0.46, -0.18),
    (0.66, 0.00),
    (0.83, 0.27),
    (1.0, 0.56),
];
/// Tail feathers of the gull, pointing down and forward across the sea.
const GULL_TAIL: [Vec2; 2] = [Vec2::new(0.26, -0.22), Vec2::new(-0.21, -0.42)];
/// Lettering across the navy field.
const EMBLEM_LETTERING: Lettering = Lettering {
    x_scale: 1.40,
    gap: 0.33,
    space: 0.42,
};

/// Evaluates the NOAA emblem on the fin: a navy bell carrying white `"NOAA"` over a light-blue
/// sea. The gull between them is unpainted, so the white fin shows through to the disc's edge.
pub(crate) fn noaa_meatball(at: Vec2, diameter_in: f32, aa: f32) -> Option<InkPaint> {
    let r = diameter_in * 0.5;
    let q = at / r; // Normalized disc coordinates in [-1, 1].
    let aa_n = (0.5 * aa / r).max(0.004);
    let outside = q.length() - 1.0;
    let below = |edge: &[(f32, f32)]| {
        let (y, slope) = fair_knots(edge, q.x);
        (y - q.y) / slope.hypot(1.0)
    };
    let navy = outside.max(below(NAVY_EDGE));
    let [root, tip] = GULL_TAIL;
    let along = ((q - root).dot(tip - root) / (tip - root).length_squared()).clamp(0.0, 1.0);
    let tail = q.distance(root + (tip - root) * along) - 0.045;
    let sea = outside.max(-below(SEA_EDGE)).max(-tail);

    let text_h = 0.22_f32;
    let text_w = EMBLEM_LETTERING.width("NOAA") * text_h;
    let local = Vec2::new(q.x - 0.03 + text_w * 0.5, q.y - 0.36) / text_h;
    let word = EMBLEM_LETTERING.outline_distance("NOAA", local, 0.15) * text_h;
    let (colour, field) = if navy < sea {
        (NAVY_BLUE_RGB, navy.max(-word))
    } else {
        (SKY_BLUE_RGB * 1.25, sea)
    };
    let cover = 1.0 - smooth(-aa_n, aa_n, field);
    (cover > 0.0).then_some(InkPaint { colour, cover })
}

/// Circular Hurricane Hunter character emblem at port cabin door (`Miss Piggy`
/// for `N43rf`, `Kermit` for `N42rf`).
pub(crate) fn character_badge(
    at: Vec2,
    diameter_in: f32,
    livery: Wp3dLivery,
    aa: f32,
) -> Option<InkPaint> {
    let r = diameter_in * 0.5;
    let dist = at.length();
    let cover = 1.0 - smooth(r - 0.5 * aa, r + 0.5 * aa, dist);
    if cover <= 0.0 {
        return None;
    }
    let q = at / r;
    let aa_n = (aa / r).max(0.008);
    let mut colour = WHITE_RGB * 0.96;

    // Outer navy badge ring + inner hurricane red accent arc.
    let ring = smooth(0.84 - aa_n, 0.88 + aa_n, dist / r);
    colour = colour.lerp(NAVY_BLUE_RGB, ring);

    match livery {
        Wp3dLivery::N43rf => paint_miss_piggy(&mut colour, q, aa_n, ring),
        Wp3dLivery::N42rf => paint_kermit(&mut colour, q, aa_n, ring),
    }
    Some(InkPaint { colour, cover })
}

fn paint_miss_piggy(colour: &mut Vec3, q: Vec2, aa_n: f32, ring: f32) {
    let hair = 1.0
        - smooth(
            0.58 - aa_n,
            0.58 + aa_n,
            (q - Vec2::new(0.0, 0.10)).length(),
        );
    let face = 1.0
        - smooth(
            0.38 - aa_n,
            0.38 + aa_n,
            (q - Vec2::new(0.02, -0.02)).length(),
        );
    let scarf_d = ((q - Vec2::new(0.0, -0.46)) * Vec2::new(0.9, 1.6)).length();
    let scarf = 1.0 - smooth(0.34 - aa_n, 0.34 + aa_n, scarf_d);
    let eyes = (1.0 - smooth(0.06, 0.08, (q - Vec2::new(-0.11, 0.06)).length()))
        .max(1.0 - smooth(0.06, 0.08, (q - Vec2::new(0.14, 0.06)).length()));
    *colour = colour.lerp(Vec3::new(0.76, 0.52, 0.10), hair * (1.0 - ring));
    *colour = colour.lerp(Vec3::new(0.84, 0.42, 0.44), face);
    *colour = colour.lerp(Vec3::new(0.32, 0.07, 0.40), scarf * (1.0 - ring));
    *colour = colour.lerp(INK_BLACK_RGB, eyes);
}

fn paint_kermit(colour: &mut Vec3, q: Vec2, aa_n: f32, ring: f32) {
    let head = 1.0
        - smooth(
            0.46 - aa_n,
            0.46 + aa_n,
            (q - Vec2::new(0.0, -0.04)).length(),
        );
    let collar_d = ((q - Vec2::new(0.0, -0.50)) * Vec2::new(0.75, 1.7)).length();
    let collar = 1.0 - smooth(0.36 - aa_n, 0.36 + aa_n, collar_d);
    let eye_l = 1.0
        - smooth(
            0.15 - aa_n,
            0.15 + aa_n,
            (q - Vec2::new(-0.18, 0.30)).length(),
        );
    let eye_r = 1.0
        - smooth(
            0.15 - aa_n,
            0.15 + aa_n,
            (q - Vec2::new(0.18, 0.30)).length(),
        );
    let pupil = (1.0 - smooth(0.05, 0.07, (q - Vec2::new(-0.18, 0.30)).length()))
        .max(1.0 - smooth(0.05, 0.07, (q - Vec2::new(0.18, 0.30)).length()));
    let smile_d = ((q - Vec2::new(0.0, -0.14)) * Vec2::new(0.35, 1.8)).length() - 0.04;
    let smile = 1.0 - smooth(0.05, 0.07, smile_d);
    *colour = colour.lerp(Vec3::new(0.14, 0.52, 0.10), head.max(collar) * (1.0 - ring));
    *colour = colour.lerp(WHITE_RGB, eye_l.max(eye_r));
    *colour = colour.lerp(INK_BLACK_RGB, pupil);
    *colour = colour.lerp(INSIGNIA_RED_RGB, smile * head);
}

/// Aft port mission flags grid (top 2 rows of visited-country flags) above neat
/// rows of red hurricane eye-wall penetration symbols (visible below aft cheatline
/// on `user_01`).
pub(crate) fn mission_grid(
    at: Vec2,
    width_in: f32,
    height_in: f32,
    livery: Wp3dLivery,
    aa: f32,
) -> Option<InkPaint> {
    let half = Vec2::new(width_in * 0.5, height_in * 0.5);
    if box_sdf(at, half + Vec2::splat(aa)) > 0.0 {
        return None;
    }
    let u = (at.x + half.x) / width_in;
    let v = (at.y + half.y) / height_in;
    // Upper half (v >= 0.46): 2 rows x 10 visited-country flags.
    if v >= 0.46 {
        return paint_country_flag_cell(u, (v - 0.48) / 0.52, livery, aa / height_in);
    }
    // Lower half (v < 0.44): rows of red hurricane storm-eye symbols.
    paint_hurricane_tally_cell(u, v / 0.44, livery, aa / height_in)
}

fn paint_country_flag_cell(u: f32, v: f32, livery: Wp3dLivery, aa_n: f32) -> Option<InkPaint> {
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return None;
    }
    let cols = 10.0_f32;
    let rows = 2.0_f32;
    let col = (u * cols).floor() as u32;
    let row = (v * rows).floor() as u32;
    let fx = (u * cols).fract();
    let fy = (v * rows).fract();
    // Crisp margin between miniature flags.
    let pad_x = 0.08_f32;
    let pad_y = 0.14_f32;
    let d = box_sdf(
        Vec2::new(fx - 0.5, fy - 0.5),
        Vec2::new(0.5 - pad_x, 0.5 - pad_y),
    );
    let cover = 1.0 - smooth(-aa_n, aa_n, d);
    if cover <= 0.0 {
        return None;
    }
    let idx = row
        .wrapping_mul(10)
        .wrapping_add(col)
        .wrapping_add(if livery == Wp3dLivery::N42rf { 3 } else { 0 });
    let lx = ((fx - pad_x) / (1.0 - 2.0 * pad_x)).clamp(0.0, 1.0);
    let ly = ((fy - pad_y) / (1.0 - 2.0 * pad_y)).clamp(0.0, 1.0);
    let colour = mini_flag_pattern(idx % 6, lx, ly);
    Some(InkPaint { colour, cover })
}

fn mini_flag_pattern(kind: u32, lx: f32, ly: f32) -> Vec3 {
    let green = Vec3::new(0.03, 0.34, 0.08);
    let gold = Vec3::new(0.80, 0.56, 0.03);
    match kind {
        // Horizontal tricolor (red / white / blue).
        0 => {
            if ly > 0.66 {
                FLAG_RED_RGB
            } else if ly > 0.33 {
                WHITE_RGB
            } else {
                FLAG_BLUE_RGB
            }
        }
        // Vertical tricolor (green / white / red — e.g. Mexico).
        1 => {
            if lx < 0.33 {
                green
            } else if lx < 0.66 {
                WHITE_RGB
            } else {
                FLAG_RED_RGB
            }
        }
        // Cross flag (UK / Nordic).
        2 => {
            if (lx - 0.5).abs() < 0.14 || (ly - 0.5).abs() < 0.18 {
                FLAG_RED_RGB
            } else {
                FLAG_BLUE_RGB
            }
        }
        // Tropical gold / aquamarine / black triangle (Bahamas / Jamaica).
        3 => {
            if (ly - 0.5).abs() < 0.18 {
                gold
            } else {
                SKY_BLUE_RGB
            }
        }
        // White with red rising sun (Japan) / red maple leaf (Canada).
        4 => {
            if (lx - 0.5).hypot(ly - 0.5) < 0.24 {
                FLAG_RED_RGB
            } else {
                WHITE_RGB
            }
        }
        // US-style stripes + canton.
        _ => {
            if lx < 0.42 && ly > 0.48 {
                FLAG_BLUE_RGB
            } else if ((ly * 7.0) as u32).is_multiple_of(2) {
                FLAG_RED_RGB
            } else {
                WHITE_RGB
            }
        }
    }
}

fn paint_hurricane_tally_cell(u: f32, v: f32, livery: Wp3dLivery, aa_n: f32) -> Option<InkPaint> {
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return None;
    }
    let cols = if livery == Wp3dLivery::N43rf {
        16.0
    } else {
        14.0
    };
    let rows = 3.0_f32;
    let col = (u * cols).floor() as u32;
    let row = (v * rows).floor() as u32;
    // Last row partially filled for realistic active hurricane tally.
    let max_last = if livery == Wp3dLivery::N43rf { 12 } else { 9 };
    if row == 0 && col >= max_last {
        return None;
    }
    let cx = (u * cols).fract() - 0.5;
    let cy = (v * rows).fract() - 0.5;
    let r = cx.hypot(cy);
    // Classic NOAA red tropical cyclone symbol: hollow eye ring + two curved spiral arms.
    let eye_ring = smooth(0.10, 0.13, r) * (1.0 - smooth(0.24, 0.28 + aa_n, r));
    let upper_arm = 1.0
        - smooth(
            0.06,
            0.09 + aa_n,
            (Vec2::new(cx - 0.10, cy - 0.28)).length(),
        );
    let lower_arm = 1.0
        - smooth(
            0.06,
            0.09 + aa_n,
            (Vec2::new(cx + 0.10, cy + 0.28)).length(),
        );
    let cover = eye_ring.max(upper_arm).max(lower_arm).clamp(0.0, 1.0);
    (cover > 0.02).then_some(InkPaint {
        colour: INSIGNIA_RED_RGB,
        cover,
    })
}

/// Evaluates an orange-yellow arrow lettered `RESCUE`, pointing along `+x` in local `at` inches.
/// `upside_down` turns the word so it still reads upright on arrows that point left.
pub(crate) fn rescue_arrow(
    at: Vec2,
    length_in: f32,
    width_in: f32,
    upside_down: bool,
    aa: f32,
) -> Option<InkPaint> {
    let half_l = length_in * 0.5;
    if at.x.abs() > half_l + aa || at.y.abs() > width_in + aa {
        return None;
    }
    let neck = half_l - 1.05 * width_in;
    let shaft_half = 0.30 * width_in;
    let shaft_mid = 0.5 * (neck - half_l);
    let shaft_d = box_sdf(
        at - Vec2::new(shaft_mid, 0.0),
        Vec2::new(neck - shaft_mid, shaft_half),
    );
    let head_d = if (neck..=half_l).contains(&at.x) {
        at.y.abs() - 0.62 * (half_l - at.x)
    } else {
        f32::INFINITY
    };
    let cover = 1.0 - smooth(-0.5 * aa, 0.5 * aa, shaft_d.min(head_d));
    if cover <= 0.0 {
        return None;
    }
    let text_h = 1.25 * shaft_half;
    let flip = if upside_down { -1.0 } else { 1.0 };
    let from_mid = (at - Vec2::new(shaft_mid, 0.0)) * flip / text_h;
    let local = from_mid + Vec2::new(0.5 * Lettering::STENCIL.width("RESCUE"), 0.5);
    let word_d = Lettering::STENCIL.outline_distance("RESCUE", local, 0.09) * text_h;
    let word = 1.0 - smooth(-0.5 * aa, 0.5 * aa, word_d);
    Some(InkPaint {
        colour: RESCUE_YELLOW_RGB.lerp(INK_BLACK_RGB, word),
        cover,
    })
}

/// Evaluates a red-and-white dashed rescue cut-in box (`16" x 16"` on forward lower fuselage).
pub(crate) fn dashed_cut_box(at: Vec2, size_in: Vec2, aa: f32) -> Option<InkPaint> {
    let half = size_in * 0.5;
    let d_outer = box_sdf(at, half);
    let border_d = d_outer.abs() - 0.55;
    let cover = 1.0 - smooth(-0.5 * aa, 0.5 * aa, border_d);
    if cover <= 0.0 {
        return None;
    }
    let along = if at.x.abs() - half.x > at.y.abs() - half.y {
        at.y
    } else {
        at.x
    };
    let dash = ((along / 3.0).rem_euclid(1.0)) < 0.58;
    Some(InkPaint {
        colour: if dash { INSIGNIA_RED_RGB } else { WHITE_RGB },
        cover,
    })
}

/// Evaluates a thin solid perimeter outline (for overwing exits and cabin door).
pub(crate) fn perimeter_outline(
    at: Vec2,
    size_in: Vec2,
    stroke_in: f32,
    colour: Vec3,
    aa: f32,
) -> Option<InkPaint> {
    let d = box_sdf(at, size_in * 0.5).abs() - stroke_in * 0.5;
    let cover = 1.0 - smooth(-0.5 * aa, 0.5 * aa, d);
    (cover > 0.0).then_some(InkPaint { colour, cover })
}

/// Signed distance to an axis-aligned rectangle of half-extents `half` (negative inside).
pub(crate) fn box_sdf(p: Vec2, half: Vec2) -> f32 {
    let q = p.abs() - half;
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}
