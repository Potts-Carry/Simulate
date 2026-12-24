//! Cyclone kinematics and agreement between the weather column and flight.
use crate::{TropicalCyclone, WeatherPhenomenon, storms::evaluate_phenomena};
use sim_atmosphere::PrecipitationKind;
use sim_geo::{Geodetic, UtcTime};

fn test_cyclone(northern: bool) -> TropicalCyclone {
    TropicalCyclone {
        eye_lat_lon: [if northern { 20.0 } else { -20.0 }, 179.95],
        reference_utc_s: 0.0,
        motion_ned_m_s: [0.0; 3],
        radius_max_wind_m: 22_000.0,
        outer_radius_m: 120_000.0,
        pressure_drop_pa: 5_800.0,
        peak_wind_m_s: 52.0,
        holland_b: 1.65,
        eye_cloud_cover: 0.0,
        northern_hemisphere: northern,
    }
}

#[test]
fn cyclone_wind_circulates_counterclockwise_in_the_north_and_clockwise_in_the_south() {
    for north in [true, false] {
        let cyclone = test_cyclone(north);
        let [lat, lon] = cyclone.eye_lat_lon;
        let dlat = cyclone.radius_max_wind_m / 111_320.0;
        let dlon = dlat / lat.to_radians().cos();
        let storms = [WeatherPhenomenon::TropicalCyclone(cyclone)];
        let wind = |lat, lon| {
            evaluate_phenomena(
                &storms,
                &Geodetic::from_degrees(lat, lon, 100.0),
                UtcTime::from_unix_seconds(0.0),
                290.0,
            )
            .wind_ned_m_s
        };
        let sign = if north { 1.0 } else { -1.0 };
        assert!(wind(lat, lon + dlon - 360.0).x * sign > 48.0);
        assert!(wind(lat, lon - dlon).x * sign < -48.0);
        assert!(wind(lat + dlat, lon).y * sign < -48.0);
        assert!(wind(lat - dlat, lon).y * sign > 48.0);
    }
}

#[test]
fn cyclone_offset_stays_local_as_the_moving_eye_crosses_the_antimeridian() {
    let mut tc = test_cyclone(true);
    tc.motion_ned_m_s = [2.0, 10.0, 0.0];
    let pos = Geodetic::from_degrees(20.0, -179.95, 0.0);
    let start = UtcTime::from_unix_seconds(0.0);
    let dx = 0.1 * 111_320.0 * 20_f64.to_radians().cos();
    let (n, e) = tc.offset_ne_m(&pos, start);
    assert!(n.abs() < 1e-6 && (e - dx).abs() < 1e-6);
    let (n, e) = tc.offset_ne_m(&pos, UtcTime::from_unix_seconds(1200.0));
    assert!((n + 2_400.0).abs() < 1e-6 && (e - dx + 12_000.0).abs() < 1e-6);
    tc.eye_lat_lon = [20.0, -179.95];
    let west = Geodetic::from_degrees(20.0, 179.95, 0.0);
    assert!((tc.offset_ne_m(&west, start).1 + dx).abs() < 1e-6);
}

#[test]
fn eyewall_shower_stops_at_the_reported_top_while_wind_continues() -> Result<(), &'static str> {
    let cyclone = test_cyclone(true);
    let [lat, lon] = cyclone.eye_lat_lon;
    let wall = Geodetic::from_degrees(lat + cyclone.radius_max_wind_m / 111_320.0, lon, 100.0);
    let utc = UtcTime::from_unix_seconds(0.0);
    let feature = WeatherPhenomenon::TropicalCyclone(cyclone);
    let layer = feature
        .cloud_layer(&wall, utc)
        .ok_or("missing eyewall")?
        .layer;
    let top = f64::from(layer.top_m);
    let sample = |height_m| {
        evaluate_phenomena(
            std::slice::from_ref(&feature),
            &Geodetic { height_m, ..wall },
            utc,
            290.0,
        )
    };
    let low = sample(wall.height_m);
    assert!(wall.height_m < f64::from(layer.base_m));
    assert_eq!(low.precip_kind, PrecipitationKind::Rain);
    assert!(low.precip_rate_mm_h > 40.0);
    let near_top = sample(0.95 * top);
    assert!(near_top.precip_rate_mm_h > 0.0 && near_top.precip_rate_mm_h < low.precip_rate_mm_h);
    for alt in [top, top + 500.0] {
        let clear = sample(alt);
        assert_eq!(clear.precip_rate_mm_h, 0.0);
        assert_eq!(clear.precip_kind, PrecipitationKind::None);
        assert_eq!(clear.turbulence_edr, 0.0);
        assert!(clear.wind_ned_m_s.length() > 0.0);
    }
    Ok(())
}

#[test]
fn legacy_cyclone_json_keeps_a_clear_eye() -> Result<(), Box<dyn std::error::Error>> {
    let mut old = serde_json::to_value(test_cyclone(true))?;
    old.as_object_mut()
        .ok_or("expected cyclone object")?
        .remove("eye_cloud_cover");
    let tc: TropicalCyclone = serde_json::from_value(old)?;
    assert!(tc.eye_cloud().is_none());
    let [lat, lon] = tc.eye_lat_lon;
    let eye = Geodetic::from_degrees(lat, lon, 1_000.0);
    let utc = UtcTime::from_unix_seconds(0.0);
    let feature = WeatherPhenomenon::TropicalCyclone(tc);
    assert_eq!(feature.cloud_layers(&eye, utc).count(), 0);
    Ok(())
}

#[test]
fn shallow_eye_cumulus_moves_with_the_storm_and_fades_under_the_wall() -> Result<(), &'static str> {
    let mut tc = test_cyclone(true);
    tc.eye_cloud_cover = 0.75;
    tc.motion_ned_m_s = [0.0, 10.0, 0.0];
    let utc = UtcTime::from_unix_seconds(2_200.0);
    let [lat, lon] = tc.eye_lat_lon;
    let radius_deg = tc.radius_max_wind_m / 111_320.0;
    let moved_lon = lon + radius_deg / lat.to_radians().cos() - 360.0;
    let position = |x: f64| Geodetic::from_degrees(lat + x * radius_deg, moved_lon, 1_000.0);
    let feature = WeatherPhenomenon::TropicalCyclone(tc);
    let eye = position(0.0);
    let low = feature.cloud_layer(&eye, utc).ok_or("missing eye cloud")?;
    assert_eq!(feature.cloud_layers(&eye, utc).count(), 1);
    assert_eq!(low.layer.coverage, 0.75);
    assert_eq!(low.layer.kind, sim_atmosphere::CloudKind::Cumuliform);
    assert!(low.layer.base_m < 1_000.0 && low.layer.top_m < 2_000.0);
    assert_eq!((low.precipitation_shaft, low.ice_fraction), (0.0, 0.0));
    let air = evaluate_phenomena(std::slice::from_ref(&feature), &eye, utc, 290.0);
    assert_eq!(air.precip_kind, PrecipitationKind::None);
    assert_eq!(air.precip_rate_mm_h, 0.0);
    let edge = position(0.63);
    let mut overlap = feature.cloud_layers(&edge, utc);
    let shelf = overlap.next().ok_or("missing shallow transition")?;
    let wall = overlap.next().ok_or("missing wall transition")?;
    assert!((shelf.layer.coverage - 0.375).abs() < 1e-5);
    assert_eq!(shelf.layer.top_m, low.layer.top_m);
    assert_eq!(wall.layer.top_m, TropicalCyclone::TOP_M);
    assert!(overlap.next().is_none());
    for pos in [position(1.0), Geodetic::from_degrees(lat, lon, 1_000.0)] {
        let mut layers = feature.cloud_layers(&pos, utc);
        let deep = layers.next().ok_or("missing moving eyewall")?;
        assert_eq!(deep.layer.top_m, TropicalCyclone::TOP_M);
        assert!(layers.next().is_none());
    }
    Ok(())
}

/// Delta at a bearing and distance from the eye of `cyclone`, 3,000 m up.
fn aloft(cyclone: &TropicalCyclone, bearing_deg: f64, radius_m: f64) -> crate::StormDelta {
    let [lat, lon] = cyclone.eye_lat_lon;
    let (s, c) = bearing_deg.to_radians().sin_cos();
    let pos = Geodetic::from_degrees(
        lat + c * radius_m / 111_320.0,
        lon + s * radius_m / (111_320.0 * lat.to_radians().cos()),
        3_000.0,
    );
    evaluate_phenomena(
        &[WeatherPhenomenon::TropicalCyclone(cyclone.clone())],
        &pos,
        UtcTime::from_unix_seconds(0.0),
        290.0,
    )
}

#[test]
fn spiral_bands_bring_showers_and_bumps_with_dry_gaps_between() {
    let cyclone = test_cyclone(true);
    let ring: Vec<_> = (0..120)
        .map(|i| aloft(&cyclone, f64::from(i) * 3.0, 58_000.0))
        .collect();
    let wettest = ring.iter().map(|d| d.precip_rate_mm_h).fold(0.0, f64::max);
    let dry = ring.iter().filter(|d| d.precip_rate_mm_h < 0.5).count();
    assert!((8.0..42.0).contains(&wettest), "band rain {wettest} mm/h");
    assert!((20..100).contains(&dry), "{dry} of 120 bearings are dry");
    for delta in &ring {
        let wet = delta.precip_rate_mm_h > 8.0;
        assert!(
            !wet || delta.turbulence_edr > 0.12,
            "a shower without bumps"
        );
    }
}

#[test]
fn eyewall_air_rises_on_balance_and_the_eye_stays_calm() {
    let cyclone = test_cyclone(true);
    let vertical: Vec<f64> = (0..200)
        .map(|i| {
            -aloft(&cyclone, 40.0, 16_000.0 + 60.0 * f64::from(i))
                .wind_ned_m_s
                .z
        })
        .collect();
    let mean = vertical.iter().sum::<f64>() / 200.0;
    let strongest = vertical.iter().copied().fold(f64::MIN, f64::max);
    let sinking = vertical.iter().copied().fold(f64::MAX, f64::min);
    assert!((0.4..3.5).contains(&mean), "mean ascent {mean} m/s");
    assert!((3.5..9.0).contains(&strongest), "updraft {strongest} m/s");
    assert!((-5.0..-0.5).contains(&sinking), "downdraft {sinking} m/s");
    let eye = aloft(&cyclone, 40.0, 4_000.0);
    assert_eq!((eye.wind_ned_m_s.z, eye.precip_rate_mm_h), (0.0, 0.0));
}

#[test]
fn rain_holds_to_the_melting_level_and_its_echo_falls_six_db_a_kilometre_above() {
    let cyclone = test_cyclone(true);
    let [lat, lon] = cyclone.eye_lat_lon;
    let wall = lat + cyclone.radius_max_wind_m / 111_320.0;
    let storms = [WeatherPhenomenon::TropicalCyclone(cyclone)];
    let rain = |height_m| {
        evaluate_phenomena(
            &storms,
            &Geodetic::from_degrees(wall, lon, height_m),
            UtcTime::from_unix_seconds(0.0),
            290.0,
        )
        .precip_rate_mm_h
    };
    assert!((rain(4_900.0) / rain(500.0) - 1.0).abs() < 1e-9);
    let echo_db = |height_m: f64| 13.5 * rain(height_m).log10();
    for height_m in [5_000.0, 7_000.0, 9_000.0] {
        let fall = echo_db(height_m) - echo_db(height_m + 1_000.0);
        assert!((fall - 6.0).abs() < 1e-6, "{height_m}: {fall}");
    }
}

#[test]
fn wind_and_pressure_die_away_past_the_outer_radius_without_a_step() {
    let cyclone = test_cyclone(true);
    let [lat, lon] = cyclone.eye_lat_lon;
    let outer = cyclone.outer_radius_m;
    let storms = [WeatherPhenomenon::TropicalCyclone(cyclone)];
    let at = |radius_m: f64| {
        evaluate_phenomena(
            &storms,
            &Geodetic::from_degrees(lat + radius_m / 111_320.0, lon, 1_500.0),
            UtcTime::from_unix_seconds(0.0),
            290.0,
        )
    };
    let edge = at(outer);
    assert!(edge.wind_ned_m_s.length() > 5.0);
    for step in 0..100 {
        let radius = outer * (0.95 + 0.005 * f64::from(step));
        let (here, next) = (at(radius), at(radius + 0.005 * outer));
        let gust = (next.wind_ned_m_s - here.wind_ned_m_s).length();
        assert!(gust < 0.6, "{gust} m/s at {radius} m");
        assert!((next.pressure_delta_pa - here.pressure_delta_pa).abs() < 40.0);
    }
    let clear = at(1.36 * outer);
    assert_eq!(clear.wind_ned_m_s.length(), 0.0);
    assert_eq!(clear.pressure_delta_pa, 0.0);
    assert_eq!(at(1.01 * outer).precip_rate_mm_h, 0.0);
}

#[test]
fn cloud_closes_the_sky_wherever_it_rains_and_opens_between_the_bands() {
    let cyclone = test_cyclone(true);
    let [lat, lon] = cyclone.eye_lat_lon;
    let feature = WeatherPhenomenon::TropicalCyclone(cyclone.clone());
    let mut thinnest = 1.0_f32;
    for radius_m in [22_000.0, 40_000.0, 58_000.0, 70_000.0] {
        for bearing in (0..360).step_by(5).map(f64::from) {
            let (s, c) = bearing.to_radians().sin_cos();
            let pos = Geodetic::from_degrees(
                lat + c * radius_m / 111_320.0,
                lon + s * radius_m / (111_320.0 * lat.to_radians().cos()),
                3_000.0,
            );
            let cover = feature
                .cloud_layer(&pos, UtcTime::from_unix_seconds(0.0))
                .map_or(0.0, |sample| sample.layer.coverage);
            let rain = aloft(&cyclone, bearing, radius_m).precip_rate_mm_h;
            assert!(
                rain < 2.0 || cover > 0.75,
                "{rain} mm/h under {cover} of cloud at {radius_m} m, {bearing} degrees"
            );
            thinnest = thinnest.min(cover);
        }
    }
    assert!(thinnest < 0.5, "no gap opens between the bands: {thinnest}");
}
