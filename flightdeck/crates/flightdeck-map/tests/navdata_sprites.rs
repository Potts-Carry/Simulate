//! Integration tests for SDF aeronautical vector sprite rasterization.

use std::collections::HashMap;

use flightdeck_map::{RenderedAeroSprite, render_aero_sprite_rgba};

fn pixel_at(img: &RenderedAeroSprite, x: u32, y: u32) -> [u8; 4] {
    let off = usize::try_from((y * img.width + x) * 4).unwrap_or(0);
    [
        img.rgba.get(off).copied().unwrap_or(0),
        img.rgba.get(off + 1).copied().unwrap_or(0),
        img.rgba.get(off + 2).copied().unwrap_or(0),
        img.rgba.get(off + 3).copied().unwrap_or(0),
    ]
}

fn all_sprite_bases() -> &'static [&'static str] {
    &[
        "apt_xl_b_f_b_r030_x090",
        "apt_xl_b_f_b_r000",
        "apt_h_b_f_r000",
        "apt_h_m_f_b_r060",
        "apt_h_m_r030",
        "apt_s_m_f",
        "apt_s_m",
        "apt_r_m",
        "apt_heli_m",
        "apt_sea_c",
        "apt_mil_b",
        "apt_ov_b_f",
        "apt_ov_b",
        "apt_ov_m_f",
        "apt_ov_m",
        "apt_ov_mil",
        "apt_beacon_b",
        "apt_beacon_m",
        "apt_beacon_c",
        "nav_vor",
        "nav_vordme",
        "nav_vortac",
        "nav_tacan",
        "nav_dme",
        "nav_ndb",
        "nav_ndb_ifr",
        "nav_ndb_dme",
        "nav_ndb_dme_ifr",
        "nav_mag_rose",
        "fix_rp_compulsory",
        "fix_rp_open",
        "fix_wp_compulsory",
        "fix_wp_open",
        "fix_wp_flyover_compulsory",
        "fix_wp_flyover_open",
        "fix_vfr_wp",
        "fix_vfr_flag",
        "fix_cnf",
        "site_planetary",
    ]
}

fn dump_sprites_if_requested(specs: &[&str]) -> Result<(), String> {
    let Ok(dump_dir) = std::env::var("SIM_SPRITE_DUMP_DIR") else {
        return Ok(());
    };
    let root = std::path::Path::new(&dump_dir);
    std::fs::create_dir_all(root).map_err(|e| format!("mkdir failed: {e}"))?;
    for base in specs {
        for spec in [
            (*base).to_owned(),
            format!("{base}_lh"),
            format!("selected:{base}"),
        ] {
            if let Some(img) = render_aero_sprite_rgba(&spec, 3.0) {
                let mut blob = format!("{} {}\n", img.width, img.height).into_bytes();
                blob.extend_from_slice(&img.rgba);
                std::fs::write(root.join(format!("{}.rgba3", spec.replace(':', "_"))), blob)
                    .map_err(|e| format!("write failed: {e}"))?;
            }
        }
    }
    Ok(())
}

#[test]
fn aero_sprites_honor_corners_and_halos() -> Result<(), String> {
    let specs = all_sprite_bases();
    for base in specs {
        for suffix in ["", "_lh"] {
            let spec = format!("{base}{suffix}");
            let img = render_aero_sprite_rgba(&spec, 2.0)
                .ok_or_else(|| format!("missing sprite {spec}"))?;
            let (w, h) = (img.width, img.height);
            for (cx, cy) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
                assert_eq!(
                    pixel_at(&img, cx, cy)[3],
                    0,
                    "corner ({cx},{cy}) must be transparent on {spec}"
                );
            }
            let peak = img
                .rgba
                .iter()
                .skip(3)
                .step_by(4)
                .copied()
                .max()
                .unwrap_or(0);
            assert!(peak >= 200, "low peak alpha for {spec}: {peak}");
        }
    }

    // Zero white halo on light-chart sprites (`_lh`): exterior pixels stay transparent (alpha == 0).
    let vor_lh = render_aero_sprite_rgba("nav_vor_lh", 2.0).ok_or("missing nav_vor_lh")?;
    assert_eq!(
        pixel_at(&vor_lh, vor_lh.width / 2, vor_lh.height / 2 - 20)[3],
        0
    );
    let soft_lh = render_aero_sprite_rgba("apt_s_m_lh", 2.0).ok_or("missing apt_s_m_lh")?;
    assert_eq!(
        pixel_at(&soft_lh, soft_lh.width / 2, soft_lh.height / 2)[3],
        0
    );
    assert_eq!(
        pixel_at(&soft_lh, soft_lh.width / 2 + 23, soft_lh.height / 2)[3],
        0
    );
    let mag_rose = render_aero_sprite_rgba("nav_mag_rose", 2.0).ok_or("missing nav_mag_rose")?;
    assert!(pixel_at(&mag_rose, mag_rose.width / 2, mag_rose.height / 2 - 40)[3] >= 180);

    dump_sprites_if_requested(specs)
}

/// The sign of a selected place with `symbol`, at two pixels in a point.
fn sign_of(symbol: &str) -> Result<RenderedAeroSprite, String> {
    render_aero_sprite_rgba(&format!("selected:{symbol}"), 2.0)
        .ok_or_else(|| format!("no sign for {symbol}"))
}

fn luminance([red, green, blue, _]: [u8; 4]) -> f64 {
    let linear = |channel: u8| {
        let value = f64::from(channel) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

#[test]
fn every_sign_of_a_selected_place_has_a_light_edge_a_dark_line_and_a_light_ground()
-> Result<(), String> {
    for symbol in all_sprite_bases().iter().chain(&["spot"]) {
        let sign = sign_of(symbol)?;
        assert_eq!(pixel_at(&sign, 0, 0)[3], 0, "{symbol} fills its corner");
        // From each side through the middle.
        let (last, middle) = (sign.width - 1, sign.width / 2);
        for walk in 0..4 {
            let mut bands = Vec::new();
            for step in 0..sign.width {
                let pixel = match walk {
                    0 => pixel_at(&sign, step, middle),
                    1 => pixel_at(&sign, last - step, middle),
                    2 => pixel_at(&sign, middle, step),
                    _ => pixel_at(&sign, middle, last - step),
                };
                let band = match pixel {
                    [.., 0..=250] => continue,
                    [205..=225, 205..=225, 205..=225, _] => 'w',
                    [..=25, ..=25, ..=25, _] => 'b',
                    _ => continue,
                };
                if bands.last() != Some(&band) {
                    bands.push(band);
                }
            }
            assert_eq!(
                bands.get(..3),
                Some(&['w', 'b', 'w'][..]),
                "{symbol}, side {walk}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_sign_does_not_dazzle_at_night() -> Result<(), String> {
    for symbol in all_sprite_bases().iter().chain(&["spot"]) {
        let brightest = sign_of(symbol)?
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] > 0)
            .map(|pixel| luminance(*pixel))
            .fold(0.0, f64::max);
        // White has 1.
        assert!(
            (0.6..=0.72).contains(&brightest),
            "{symbol}: {brightest:.2}"
        );
    }
    Ok(())
}

#[test]
fn the_inks_of_a_sign_stand_out_on_its_ground() -> Result<(), String> {
    for symbol in all_sprite_bases() {
        let sign = sign_of(symbol)?;
        let mut inks = HashMap::<[u8; 4], usize>::new();
        for &pixel in sign.rgba.as_chunks::<4>().0 {
            let is_line = pixel[..3].iter().all(|channel| *channel < 10);
            // The runways in the symbol of an airport have the colour of the ground.
            let is_ground = pixel[..3].iter().all(|channel| *channel > 200);
            if pixel[3] == 255 && !is_line && !is_ground {
                *inks.entry(pixel).or_default() += 1;
            }
        }
        // The colours between the ink and the ground are on fewer pixels, along the edges.
        let (ink, _) = inks
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .ok_or_else(|| format!("{symbol} has no ink"))?;
        let ground = sign
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] == 255)
            .map(|pixel| luminance(*pixel))
            .fold(0.0, f64::max);
        let contrast = (ground + 0.05) / (luminance(ink) + 0.05);
        assert!(contrast >= 3.0, "{symbol}: {ink:?} has {contrast:.1}");
    }
    Ok(())
}

#[test]
fn a_hollow_symbol_stays_hollow_in_the_sign_and_a_solid_one_solid() -> Result<(), String> {
    let middle = |sign: &RenderedAeroSprite| pixel_at(sign, sign.width / 2, sign.height / 2);
    // Between the arms of the open star, narrow gaps lead to its middle.
    for hollow in ["fix_rp_open", "fix_wp_open", "fix_vfr_wp", "nav_mag_rose"] {
        let sign = sign_of(hollow)?;
        let beside = pixel_at(&sign, sign.width / 2 + 3, sign.height / 2 + 1);
        assert!(luminance(beside) > 0.6, "{hollow}: {beside:?}");
    }
    let solid = middle(&sign_of("fix_rp_compulsory")?);
    assert!(solid[3] == 255 && solid[0] < 60, "{solid:?}");
    Ok(())
}

#[test]
fn the_star_of_a_beacon_is_not_part_of_the_sign() -> Result<(), String> {
    assert_eq!(sign_of("apt_h_m_f_b_r060")?, sign_of("apt_h_m_f_r060")?);
    Ok(())
}

fn assert_overview_and_beacon_sprites() -> Result<(), String> {
    for ov_spec in ["apt_ov_b", "apt_ov_m_f", "apt_ov_mil"] {
        let ov =
            render_aero_sprite_rgba(ov_spec, 2.0).ok_or_else(|| format!("missing {ov_spec}"))?;
        assert!(pixel_at(&ov, ov.width / 2, ov.height / 2)[3] < 15);
        assert!(pixel_at(&ov, ov.width / 2 + 11, ov.height / 2)[3] >= 180);
    }

    let bcn = render_aero_sprite_rgba("apt_beacon_b", 2.0).ok_or("missing apt_beacon_b")?;
    assert!(pixel_at(&bcn, bcn.width / 2, bcn.height / 2)[3] < 20);
    assert!(pixel_at(&bcn, bcn.width / 2, bcn.height / 2 - 12)[3] >= 180);
    let bcn_tip = pixel_at(&bcn, bcn.width / 2, bcn.height / 2 - 15);
    assert!(
        bcn_tip[3] >= 80 && bcn_tip[2] < 45,
        "expected dark exterior stroke on apt_beacon_b tip, got {bcn_tip:?}"
    );

    for beacon_spec in ["apt_h_m_f_b_r060", "apt_xl_b_f_b_r030_x090"] {
        let img = render_aero_sprite_rgba(beacon_spec, 2.0).ok_or("missing beacon sprite")?;
        let cx = img.width / 2;
        let star_y = (img.height as f32 * 0.5 - 14.8 * 2.0).round() as u32;
        assert!(pixel_at(&img, cx, star_y)[3] < 40);
        assert!(pixel_at(&img, cx, star_y.saturating_sub(5))[3] >= 180);
        assert_eq!(pixel_at(&img, cx - 16, star_y)[3], 0);
        assert_eq!(pixel_at(&img, cx + 16, star_y)[3], 0);
    }
    Ok(())
}

#[test]
fn aero_sprites_render_hollow_airports_and_beacon_star() -> Result<(), String> {
    let hollow = render_aero_sprite_rgba("apt_s_m_f", 2.0).ok_or("missing apt_s_m_f")?;
    assert_eq!(pixel_at(&hollow, hollow.width / 2, hollow.height / 2)[3], 0);
    let ring_px = pixel_at(&hollow, hollow.width / 2 + 14, hollow.height / 2);
    assert!(
        ring_px[3] >= 200 && ring_px[0] > ring_px[1] && ring_px[2] > ring_px[1],
        "bad soft ring {ring_px:?}"
    );

    let hard_blue =
        render_aero_sprite_rgba("apt_h_b_f_r000", 2.0).ok_or("missing apt_h_b_f_r000")?;
    let rwy_fill = pixel_at(&hard_blue, hard_blue.width / 2, hard_blue.height / 2);
    assert!(rwy_fill[3] >= 240 && rwy_fill[0] >= 235 && rwy_fill[1] >= 235 && rwy_fill[2] >= 235);
    let disc_body = pixel_at(&hard_blue, hard_blue.width / 2 + 9, hard_blue.height / 2);
    assert!(disc_body[3] >= 220 && disc_body[2] > disc_body[0].saturating_add(80));

    let ext_blue = render_aero_sprite_rgba("apt_xl_b_f_b_r030_x090", 2.0)
        .ok_or("missing apt_xl_b_f_b_r030_x090")?;
    let ext_center = pixel_at(&ext_blue, ext_blue.width / 2, ext_blue.height / 2);
    assert!(
        ext_center[3] >= 240
            && ext_center[0] >= 235
            && ext_center[1] >= 235
            && ext_center[2] >= 235
    );

    // Thin dark exterior perimeter stroke on circular airport icons (`r_outer + ~0.4 pt`).
    let ov_b = render_aero_sprite_rgba("apt_ov_b", 2.0).ok_or("missing apt_ov_b")?;
    let ov_edge = pixel_at(&ov_b, ov_b.width / 2 + 13, ov_b.height / 2);
    assert!(
        ov_edge[3] >= 120 && ov_edge[2] < 40,
        "expected thin dark outline on apt_ov_b, got {ov_edge:?}"
    );

    assert_overview_and_beacon_sprites()
}

#[test]
fn iac_waypoint_sprites_render_hollow_open_stars_and_flyover_rings() -> Result<(), String> {
    let wp_comp =
        render_aero_sprite_rgba("fix_wp_compulsory", 2.0).ok_or("missing fix_wp_compulsory")?;
    assert!(pixel_at(&wp_comp, wp_comp.width / 2, wp_comp.height / 2)[3] >= 240);
    assert!(pixel_at(&wp_comp, wp_comp.width / 2 + 11, wp_comp.height / 2)[3] >= 200);

    let wp_open = render_aero_sprite_rgba("fix_wp_open", 2.0).ok_or("missing fix_wp_open")?;
    assert_eq!(
        pixel_at(&wp_open, wp_open.width / 2, wp_open.height / 2)[3],
        0
    );
    assert!(pixel_at(&wp_open, wp_open.width / 2 + 11, wp_open.height / 2)[3] >= 200);
    assert!(pixel_at(&wp_open, wp_open.width / 2, wp_open.height / 2 - 11)[3] >= 200);

    let wp_fo =
        render_aero_sprite_rgba("fix_wp_flyover_open", 2.0).ok_or("missing fix_wp_flyover_open")?;
    assert_eq!(pixel_at(&wp_fo, wp_fo.width / 2, wp_fo.height / 2)[3], 0);
    assert!(pixel_at(&wp_fo, wp_fo.width / 2 + 20, wp_fo.height / 2)[3] >= 180);
    Ok(())
}
