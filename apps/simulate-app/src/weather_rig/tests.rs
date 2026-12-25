use super::*;
use crate::supervisor_rig::default_delaware_spawn;

#[test]
fn clear_isa_produces_clear_render_frame_and_standard_qnh() {
    let rig = WeatherRig::new();
    let pos = default_delaware_spawn();
    let utc = UtcTime::from_unix_seconds(1_780_000_000.0);
    let render = rig.build_render_frame(
        &pos,
        utc,
        55.0,
        [0.0; 3],
        true,
        WindshieldFlightInputs::default(),
    );
    assert!(render.is_clear());
    let status = rig.telemetry_status("KDOV", &pos, utc, 180.0, 55.0, 1_013.25);
    assert_eq!(status.preset, WeatherPreset::ClearIsa);
    assert!((status.qnh_hpa - 1_013.25).abs() < 0.05);
}

#[test]
fn thunderstorm_and_aircraft_equipment_gating_update_render() {
    let mut rig = WeatherRig::new();
    let pos = default_delaware_spawn();
    let utc = UtcTime::from_unix_seconds(1_780_000_000.0);
    rig.select_preset(WeatherPreset::ThunderstormSquall, &pos, utc);
    let glass = WindshieldFlightInputs {
        propwash_m_s: 16.0,
        ..WindshieldFlightInputs::default()
    };
    let render = rig.build_render_frame(&pos, utc, 55.0, [0.0, 0.0, 55.0], true, glass);
    assert!(!render.is_clear());
    assert!(render.cloud_count > 0);
    assert!(render.storm_count > 0);

    // Default C172 GA aircraft has NO wiper or Clear View Screen installed.
    assert!(!rig.toggle_clear_view_screen());
    assert_eq!(rig.cycle_wiper_mode(), WindshieldWiperMode::Off);

    // Switching to heavy jet equipment unlocks wipers & Clear View Screen.
    rig.set_windshield_equipment(sim_render::WindshieldEquipment::HEAVY_WIPER_JET);
    assert!(rig.toggle_clear_view_screen());
    assert_eq!(rig.cycle_wiper_mode(), WindshieldWiperMode::Intermittent);
    let jet_glass = WindshieldFlightInputs {
        equipment: sim_render::WindshieldEquipment::HEAVY_WIPER_JET,
        ..WindshieldFlightInputs::default()
    };
    let with_cv = rig.build_render_frame(&pos, utc, 55.0, [0.0, 0.0, 55.0], true, jet_glass);
    assert!(with_cv.windshield.clear_view_screen);
    assert_eq!(
        with_cv.windshield.wiper_mode,
        WindshieldWiperMode::Intermittent
    );

    rig.step_custom_param(WeatherParamId::Qnh, Step::Prev, &pos, utc);
    assert_eq!(rig.preset(), WeatherPreset::Custom);
    let status = rig.telemetry_status("KDOV", &pos, utc, 90.0, 55.0, 1_013.25);
    assert!(status.metar.contains("KDOV"));

    rig.toggle_all_anti_ice();
    assert!(rig.shared().anti_ice().pitot_heat);
    assert!(rig.shared().anti_ice().carb_heat);
    assert!(rig.shared().anti_ice().airframe_deice);
}

#[test]
fn localized_eyewall_dims_the_scene_and_is_reported_without_a_duplicate_deck() {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(39.13, -75.46, 2_000.0);
    let utc = UtcTime::from_unix_seconds(1_780_000_000.0);
    rig.select_preset(WeatherPreset::HurricaneEyewall, &pos, utc);
    let wx = rig.build_render_frame(
        &pos,
        utc,
        55.0,
        [0.0; 3],
        false,
        WindshieldFlightInputs::default(),
    );
    let status = rig.telemetry_status("KDOV", &pos, utc, 180.0, 55.0, 1_013.25);
    assert!(wx.hurricane.active);
    assert!(wx.in_cloud_fraction > 0.75 && wx.overcast_ambient_dim > 0.75);
    assert!(status.cloud_coverage_pct >= 75);
    assert!(water_cover(wx) > 0.75);
    assert_eq!(wx.hurricane.peak_wind_m_s, 52.0);
    assert_eq!(wx.hurricane.holland_b, 1.65);
    assert!(wx.clouds.iter().all(|c| c.top_m != wx.hurricane.top_m));

    let eye = Geodetic::from_degrees(39.25, -75.28, 2_000.0);
    let clear = rig.build_render_frame(
        &eye,
        utc,
        55.0,
        [0.0; 3],
        false,
        WindshieldFlightInputs::default(),
    );
    assert!(clear.hurricane.active);
    assert!(clear.in_cloud_fraction < wx.in_cloud_fraction);
    assert!(clear.column_cloud_cover < wx.column_cloud_cover);
    assert!(clear.overcast_ambient_dim < wx.overcast_ambient_dim);
}

fn water_cover(wx: WeatherRenderFrame) -> f32 {
    let mut sky =
        crate::sky_rig::SkyFrame::fixed_sun(sim_geo::BodyEllipsoid::WGS84, glam::DVec3::Z);
    sky.environment.weather = wx;
    crate::environment::TruthSky::of(&sky)
        .water_weather
        .cloud_cover
}

#[test]
fn storm_core_controls_water_cloud_cover_and_telemetry_locally() {
    let mut rig = WeatherRig::new();
    let utc = UtcTime::from_unix_seconds(1_780_000_000.0);
    let anchor = Geodetic::from_degrees(39.13, -75.46, 4_500.0);
    let mut config = startup::WeatherShowcaseCase::DistantThunderstorm.config();
    config.dynamic_evolution = true;
    rig.apply_startup(&config, &anchor, utc);
    let render = |pos: &Geodetic| {
        rig.build_render_frame(
            pos,
            utc,
            55.0,
            [0.0; 3],
            false,
            WindshieldFlightInputs::default(),
        )
    };
    let outside = render(&anchor);
    assert_eq!(outside.storm_count, 1);
    assert!(water_cover(outside) < 0.5);
    let pos = Geodetic::from_degrees(39.269, -75.058, 4_500.0);
    let inside = render(&pos);
    assert!(inside.in_cloud_fraction > 0.95 && inside.overcast_ambient_dim > 0.95);
    assert!(water_cover(inside) > 0.95);
    let above = render(&Geodetic {
        height_m: 17_000.0,
        ..pos
    });
    assert_eq!(above.in_cloud_fraction, 0.0);
    assert_eq!(above.overcast_ambient_dim, 0.0);
    assert_eq!(water_cover(above), water_cover(inside));
    assert!(
        inside
            .storms
            .first()
            .is_some_and(|s| s.motion_en_m_s == [12.5, 5.0])
    );
    assert_eq!(inside.cloud_count, outside.cloud_count);
    let status = rig.telemetry_status("KDOV", &pos, utc, 180.0, 55.0, 1_013.25);
    assert!(status.cloud_coverage_pct >= 95);
}

#[test]
fn storms_stay_in_sight_far_beyond_the_decks_without_lighting_the_scene() {
    use crate::weather_rig::phenomena::extract_visual_phenomena;

    let utc = UtcTime::from_unix_seconds(1_780_000_000.0);
    let anchor = Geodetic::from_degrees(39.13, -75.46, 9_000.0);
    let world = |case: startup::WeatherShowcaseCase| {
        let mut rig = WeatherRig::new();
        rig.apply_startup(&case.config(), &anchor, utc);
        rig.shared().world().clone()
    };
    let south = |deg: f64| Geodetic::from_degrees(39.13 - deg, -75.46, 9_000.0);

    let squall = world(startup::WeatherShowcaseCase::DistantThunderstorm);
    // About 220 km away, over two minutes with many flashes.
    for second in 0..120 {
        let at = UtcTime::from_unix_seconds(1_780_000_000.0 + f64::from(second));
        let (storms, count, _) = extract_visual_phenomena(&squall, &south(2.0), at);
        assert_eq!(count, 1);
        assert!(storms.iter().all(|s| s.lightning_glow == 0.0));
    }
    assert_eq!(extract_visual_phenomena(&squall, &south(5.0), utc).1, 0);

    let cyclone = world(startup::WeatherShowcaseCase::HurricaneEye);
    assert!(
        extract_visual_phenomena(&cyclone, &south(2.5), utc)
            .2
            .active
    );
    assert!(
        !extract_visual_phenomena(&cyclone, &south(6.0), utc)
            .2
            .active
    );
}

#[test]
fn eye_cloud_is_local_to_the_column_and_clear_above_the_inversion() -> Result<(), &'static str> {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(38.92, -75.20, 2_600.0);
    let utc = UtcTime::from_unix_seconds(1_780_000_000.0);
    rig.apply_startup(
        &startup::WeatherShowcaseCase::HurricaneEye.config(),
        &pos,
        utc,
    );
    let render = |height_m| {
        rig.build_render_frame(
            &Geodetic { height_m, ..pos },
            utc,
            55.0,
            [0.0; 3],
            false,
            WindshieldFlightInputs::default(),
        )
    };
    let clear = render(pos.height_m);
    let low = clear
        .hurricane
        .eye_cloud
        .ok_or("missing shallow eye layer")?;
    assert!(low.base_m < 1_000.0 && low.top_m < pos.height_m as f32);
    assert_eq!(low.coverage, 0.75);
    assert!(low.extinction_per_m > 0.0);
    assert_eq!(clear.cloud_count, 0);
    assert_eq!(
        (clear.in_cloud_fraction, clear.overcast_ambient_dim),
        (0.0, 0.0)
    );
    assert_eq!(clear.column_cloud_cover, low.coverage);
    assert_eq!(water_cover(clear), low.coverage);
    let inside = render(1_000.0);
    assert_eq!(inside.in_cloud_fraction, low.coverage);
    assert_eq!(inside.overcast_ambient_dim, low.coverage);
    let status = rig.telemetry_status("KDOV", &pos, utc, 180.0, 55.0, 1_013.25);
    assert_eq!(status.cloud_coverage_pct, 75);
    assert!(status.metar.contains("BKN"), "{}", status.metar);
    Ok(())
}

#[test]
fn southern_showcase_tracks_the_eye_and_freezes_translation_with_weather() {
    let mut rig = WeatherRig::new();
    let utc = UtcTime::from_unix_seconds(1_780_000_000.0);
    let pos = Geodetic::from_degrees(-16.56, 179.97, 2_000.0);
    let mut cfg = startup::WeatherShowcaseCase::HurricaneEye.config();
    cfg.dynamic_evolution = true;
    rig.apply_startup(&cfg, &pos, utc);
    let then = UtcTime::from_unix_seconds(utc.unix_seconds() + 60.0);
    let eye = |rig: &WeatherRig| {
        rig.build_render_frame(
            &pos,
            then,
            55.0,
            [0.0; 3],
            false,
            WindshieldFlightInputs::default(),
        )
        .hurricane
    };
    let moving = eye(&rig);
    assert!(moving.active && moving.spin_sign < 0.0);
    assert_eq!(moving.motion_en_m_s, [-1.5, 3.0]);
    let [e, n] = moving.eye_en_m;
    assert!((e + 90.0).abs() < 0.5 && (n - 180.0).abs() < 0.5);
    assert!(!rig.toggle_dynamic(utc));
    let frozen = eye(&rig);
    assert_eq!(frozen.motion_en_m_s, [0.0; 2]);
    assert_eq!(frozen.eye_en_m, [0.0; 2]);
}

#[test]
fn a_held_thunderstorm_flashes_on_sim_time_without_drifting() {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(39.13, -75.46, 4_500.0);
    let start = UtcTime::from_unix_seconds(1_780_000_000.0);
    rig.apply_startup(
        &startup::WeatherShowcaseCase::DistantThunderstorm.config(),
        &pos,
        start,
    );
    let frame = |time| {
        rig.build_render_frame(
            &pos,
            time,
            50.0,
            [0.0; 3],
            false,
            WindshieldFlightInputs::default(),
        )
    };
    let initial = frame(start);
    let mut lit = false;
    let mut dark = false;
    for step in 0..240 {
        let time = UtcTime::from_unix_seconds(start.unix_seconds() + f64::from(step) / 30.0);
        let wx = frame(time);
        let [storm, ..] = wx.storms;
        assert_eq!(storm.motion_en_m_s, [0.0; 2]);
        assert_eq!(
            Some(storm.center_en_m),
            initial.storms.first().map(|c| c.center_en_m)
        );
        lit |= storm.lightning_glow > 0.75;
        dark |= storm.lightning_glow == 0.0;
    }
    assert!(lit && dark);
}

#[test]
fn tuning_the_wind_keeps_a_new_held_hurricane_at_the_selected_location() {
    let mut rig = WeatherRig::new();
    let pos = Geodetic::from_degrees(-20.0, 179.95, 900.0);
    let start = UtcTime::from_unix_seconds(1_780_000_000.0);
    let then = UtcTime::from_unix_seconds(start.unix_seconds() + 3_600.0);
    assert!(!rig.toggle_dynamic(start));
    rig.select_preset(WeatherPreset::HurricaneEyewall, &pos, then);
    let storm = |rig: &WeatherRig| {
        rig.build_render_frame(
            &pos,
            then,
            55.0,
            [0.0; 3],
            false,
            WindshieldFlightInputs::default(),
        )
        .hurricane
    };
    let before = storm(&rig);
    assert!(before.active && before.peak_wind_m_s > 40.0);
    assert_eq!(before.motion_en_m_s, [0.0; 2]);
    let [east, north] = before.eye_en_m;
    assert!((east - 18_800.0).abs() < 500.0 && (north - 13_350.0).abs() < 100.0);
    rig.step_custom_param(WeatherParamId::WindSpd, Step::Prev, &pos, then);
    let after = storm(&rig);
    assert_eq!(after.eye_en_m, before.eye_en_m);
    assert!((before.peak_wind_m_s - after.peak_wind_m_s - 2.5722).abs() < 0.01);
    assert_eq!(rig.preset(), WeatherPreset::HurricaneEyewall);
}
