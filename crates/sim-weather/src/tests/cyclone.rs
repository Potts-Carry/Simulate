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
