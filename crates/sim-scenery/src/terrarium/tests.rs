use super::*;

#[test]
fn decodes_the_terrarium_formula() {
    assert_eq!(decode_terrarium([128, 0, 0]), 0.0);
    assert_eq!(decode_terrarium([128, 1, 128]), 1.5);
    assert_eq!(decode_terrarium([0, 0, 0]), -32_768.0);
    assert_eq!(
        decode_terrarium([117, 72, 128]),
        117.0 * 256.0 + 72.5 - 32_768.0
    );
    assert_eq!(decode_terrarium([255, 255, 255]), 32_767.0 + 255.0 / 256.0);
}

#[test]
fn encoding_round_trips_to_the_format_step() {
    for height in [-430.25, 0.0, 1.5, 8_848.86, 31.337] {
        let decoded = decode_terrarium(encode_terrarium(height));
        assert!(
            (decoded - height).abs() <= 1.0 / 512.0,
            "{height} {decoded}"
        );
    }
}

#[test]
fn encoding_saturates_outside_the_format() {
    assert_eq!(encode_terrarium(-40_000.0), [0, 0, 0]);
    assert_eq!(encode_terrarium(40_000.0), [255, 255, 255]);
}

#[test]
fn rgb_and_rgba_decode_alike() {
    let rgb = [128, 1, 128, 128, 0, 0];
    let rgba = [128, 1, 128, 7, 128, 0, 0, 9];
    let a = TerrariumTile::from_rgb(2, 1, &rgb).unwrap();
    let b = TerrariumTile::from_rgba(2, 1, &rgba).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.texel(0, 0), Some(1.5));
    assert_eq!(a.texel(1, 0), Some(0.0));
    assert_eq!(a.texel(2, 0), None);
}

#[test]
fn rejects_pixels_that_do_not_fill_the_raster() {
    let short = TerrariumTile::from_rgb(2, 2, &[0; 11]).unwrap_err();
    assert_eq!(
        short,
        SceneryError::InvalidRaster {
            width: 2,
            height: 2,
            expected: 12,
            actual: 11
        }
    );
    assert!(TerrariumTile::from_heights(0, 0, Vec::new()).is_err());
}

#[test]
fn bilinear_interpolates_between_pixel_centres() {
    let tile = TerrariumTile::from_heights(2, 2, vec![0.0, 10.0, 20.0, 30.0]).unwrap();
    // Pixel centres are at fractions 0.25 and 0.75.
    assert_eq!(tile.sample_bilinear(0.25, 0.25), Some(0.0));
    assert_eq!(tile.sample_bilinear(0.75, 0.75), Some(30.0));
    assert_eq!(tile.sample_bilinear(0.5, 0.25), Some(5.0));
    assert_eq!(tile.sample_bilinear(0.25, 0.5), Some(10.0));
    assert_eq!(tile.sample_bilinear(0.5, 0.5), Some(15.0));
}

#[test]
fn bilinear_holds_the_edge_beyond_the_outer_centres() {
    let tile = TerrariumTile::from_heights(2, 2, vec![0.0, 10.0, 20.0, 30.0]).unwrap();
    assert_eq!(tile.sample_bilinear(0.0, 0.0), Some(0.0));
    assert_eq!(tile.sample_bilinear(1.0, 1.0), Some(30.0));
}

#[test]
fn f32_raster_storage_preserves_every_terrarium_step_bit_exact() {
    let samples = [
        [0, 0, 0],
        [0, 0, 1],
        [117, 72, 128],
        [127, 255, 255],
        [128, 0, 0],
        [128, 0, 1],
        [162, 144, 220],
        [255, 255, 254],
        [255, 255, 255],
    ];
    let mut rgb = Vec::with_capacity(samples.len() * 3);
    for px in samples {
        rgb.extend_from_slice(&px);
    }
    let tile = TerrariumTile::from_rgb(samples.len() as u32, 1, &rgb).unwrap();
    for (idx, px) in samples.iter().enumerate() {
        assert_eq!(tile.texel(idx as u32, 0), Some(decode_terrarium(*px)));
    }
}

#[test]
fn sanitize_nodata_inpaints_kjfk_corner_void_and_fringe() {
    let side = 16_u32;
    let mut heights = Vec::with_capacity((side * side) as usize);
    for y in 0..side {
        for x in 0..side {
            let valid = (x as f64 + y as f64) * 0.4;
            let h = if x <= 1 && y <= 1 {
                -32_768.0
            } else if x <= 2 && y <= 2 {
                -18_000.0
            } else if (x == 3 && y <= 3) || (y == 3 && x <= 3) {
                if (x + y) % 2 == 0 { -1_200.0 } else { -120.0 }
            } else {
                valid
            };
            heights.push(h);
        }
    }
    let mut tile = TerrariumTile::from_heights(side, side, heights).unwrap();
    let replaced = tile.sanitize_nodata(15);
    assert!(
        replaced >= 16,
        "expected void + fringe replacement, got {replaced}"
    );
    for y in 0..side {
        for x in 0..side {
            let h = tile.texel(x, y).unwrap();
            assert!(
                (0.0..=12.0).contains(&h),
                "texel ({x}, {y}) stayed out of coastal range: {h}"
            );
        }
    }
}

#[test]
fn sanitize_nodata_preserves_smooth_deep_ocean_bathymetry() {
    let side = 16_u32;
    for (zoom, step_y) in [(8_u8, 180.0), (11_u8, 80.0)] {
        let mut heights = Vec::with_capacity((side * side) as usize);
        for y in 0..side {
            for x in 0..side {
                heights.push(-50.0 - (y as f64) * step_y - (x as f64) * 15.0);
            }
        }
        let original = TerrariumTile::from_heights(side, side, heights).unwrap();
        let mut tile = original.clone();
        assert_eq!(tile.sanitize_nodata(zoom), 0, "zoom={zoom}");
        assert_eq!(tile, original, "zoom={zoom}");
    }
}

#[test]
fn sanitize_nodata_preserves_dead_sea_and_everest() {
    let mut dead_sea =
        TerrariumTile::from_heights(4, 1, vec![-430.0, -350.0, -270.0, -190.0]).unwrap();
    assert_eq!(dead_sea.sanitize_nodata(13), 0);
    assert_eq!(dead_sea.texel(0, 0), Some(-430.0));

    let mut peak = TerrariumTile::from_heights(3, 1, vec![0.0, 8_849.0, 12_000.0]).unwrap();
    assert_eq!(peak.sanitize_nodata(13), 1);
    assert_eq!(peak.texel(0, 0), Some(0.0));
    assert_eq!(peak.texel(1, 0), Some(8_849.0));
    assert_eq!(peak.texel(2, 0), Some(8_849.0));
}

#[test]
fn render_drape_preserves_disconnected_depressions() -> Result<(), crate::SceneryError> {
    let mut tile = TerrariumTile::from_heights(
        4,
        2,
        vec![-800.0, -120.0, 3.0, -425.0, -10.0, -2.0, 4.0, -4.0],
    )?;
    assert!(tile.drape_ocean_surface(None, 30.0));
    assert_eq!(tile.texel(0, 0), Some(0.0));
    assert_eq!(tile.texel(1, 1), Some(0.0));
    assert_eq!(tile.texel(2, 0), Some(3.0));
    assert_eq!(tile.texel(3, 0), Some(-425.0));
    assert_eq!(tile.texel(3, 1), Some(-4.0));
    assert!(!tile.drape_ocean_surface(None, 30.0));
    Ok(())
}

#[test]
fn ocean_mask_removes_shoal_spikes_and_preserves_inland_relief() -> Result<(), crate::SceneryError>
{
    let mut tile = TerrariumTile::from_heights(
        10,
        1,
        vec![
            64.0, -500.0, 72.0, 4.0, 26.0, 35.0, 40.0, 51.0, 233.0, 250.0,
        ],
    )?;
    let mask = [
        true, true, false, false, false, false, false, false, false, false,
    ];
    assert!(tile.drape_ocean_surface(Some(&mask), 10.0));
    assert_eq!(tile.texel(0, 0), Some(0.0));
    assert_eq!(tile.texel(1, 0), Some(0.0));
    assert!(tile.texel(2, 0).is_some_and(|h| h > 2.0 && h < 3.0));
    assert_eq!(tile.texel(3, 0), Some(4.0));
    assert_eq!(tile.texel(9, 0), Some(250.0));
    Ok(())
}

#[test]
fn submerged_shore_fill_stops_at_the_first_ridge() -> Result<(), crate::SceneryError> {
    let mut tile = TerrariumTile::from_heights(5, 1, vec![-12.0, -71.0, -12.0, 2.0, -3.0])?;
    let mask = [true, false, false, false, false];
    assert!(tile.drape_ocean_surface(Some(&mask), 10.0));
    assert_eq!(tile.texel(1, 0), Some(0.0));
    assert_eq!(tile.texel(2, 0), Some(0.0));
    assert_eq!(tile.texel(3, 0), Some(2.0));
    assert_eq!(tile.texel(4, 0), Some(-3.0));
    Ok(())
}

#[test]
fn removes_paired_coastal_overshoot_but_keeps_cliffs_and_isolated_high_ground()
-> Result<(), SceneryError> {
    // A 5 x 5 window from Delaware Bay at z10 has a 550 m step on a
    // low-lying spit. Inpaint the paired peaks from their surroundings.
    let coast = [
        [2.0, 1.0, 0.0, 6.0, 11.0],
        [-13.0, -12.0, 189.0, -137.0, 1.0],
        [-23.0, -21.0, 317.0, -234.0, 1.0],
        [-15.0, -14.0, 218.0, -162.0, 1.0],
        [0.0, 0.0, 29.0, -21.0, -95.0],
    ];
    let mut heights = vec![1.0; 9 * 9];
    for (row, line) in heights.as_chunks_mut::<9>().0.iter_mut().skip(2).zip(coast) {
        for (z, value) in row.iter_mut().skip(2).zip(line) {
            *z = value;
        }
    }
    let mut tile = TerrariumTile::from_heights(9, 9, heights)?;
    assert_eq!(tile.sanitize_nodata(10), 7);
    assert!(tile.heights_m.iter().all(|z| z.abs() < 30.0));
    assert_eq!(tile.sanitize_nodata(10), 0);

    let cliff = (0..81).map(|j| if j % 9 <= 4 { 317.0 } else { -234.0 });
    let summit = (0..81).map(|j| if j == 40 { 317.0 } else { 1.0 });
    for surface in [cliff.collect(), summit.collect()] {
        let mut tile = TerrariumTile::from_heights(9, 9, surface)?;
        assert_eq!(tile.sanitize_nodata(10), 0);
        assert_eq!(tile.texel(4, 4), Some(317.0));
    }
    Ok(())
}
