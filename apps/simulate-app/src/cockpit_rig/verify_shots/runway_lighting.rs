//! Fixed C172 eye on KDOV's 3° approaches. The offline catalog, solar direction
//! and simulation clock keep fixture levels, strobes and scenery repeatable.

use std::path::{Path, PathBuf};

use sim_geo::{LocalFrame, ecef_to_geodetic, egm96_undulation_m, geodetic_to_ecef};
use sim_scenario::OperatorViewportMode;
use sim_scenery::{
    AirportSceneryExt, LandingRunwayGeometry, TowerLightingOverride, VgsiSystem,
    builtin_airport_database, position_to_geodetic,
};

use super::{FreeFlightVehicle, ScenerySource, VerifyHarness, poll_gpu, size};
use crate::error::AppSimError;
use crate::sky_rig::SkyFrame;

fn failure(reason: impl ToString) -> AppSimError {
    AppSimError::Screenshot {
        detail: reason.to_string(),
    }
}

#[test]
#[ignore = "renders C172 final approaches on a real adapter into SIMULATE_VERIFY_OUT"]
fn render_runway_lighting_approaches() -> Result<(), AppSimError> {
    let dir = std::env::var_os("SIMULATE_VERIFY_OUT")
        .map(PathBuf::from)
        .ok_or_else(|| failure("set SIMULATE_VERIFY_OUT for runway captures"))?;
    std::fs::create_dir_all(&dir).map_err(failure)?;
    let size = size::size_px()?;
    let mut h = VerifyHarness::with_map(size, ScenerySource::Catalog)?
        .ok_or_else(|| failure("runway captures require a graphics adapter"))?;
    let info = h.gpu.adapter.get_info();
    let log = format!("{} {:?} {size:?}\n", info.name, info.backend);
    std::fs::write(dir.join("adapter.txt"), log).map_err(failure)?;
    h.flight.select_vehicle(FreeFlightVehicle::JsbsimC172)?;
    h.rig.set_test_budget(false, None);
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_viewport_mode(OperatorViewportMode::Cockpit);
    let filter = std::env::var("SIMULATE_VERIFY_SCENES").unwrap_or_default();
    for scene in filter.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if !SCENES.iter().any(|&(name, ..)| scene == name) {
            return Err(failure(format!("unknown runway scene {scene}")));
        }
    }
    for &(name, end, nm, sun) in SCENES {
        if filter.is_empty() || filter.split(',').any(|s| s.trim() == name) {
            let runway = select_runway(&mut h, end)?;
            position(&mut h, &runway, nm)?;
            capture(&mut h, &dir, name, sun)?;
        }
    }
    h.gpu.check_device()?;
    Ok(())
}

// Scene suffixes give distance to the landing threshold in tenths of a nautical mile.
const SCENES: &[(&str, &str, f64, f64)] = &[
    ("dusk-06", "01", 0.6, -1.0),
    ("dusk-15", "01", 1.5, -1.0),
    ("night-06", "19", 0.6, -12.0),
    ("night-15", "19", 1.5, -12.0),
    ("day-15", "01", 1.5, 25.0),
    ("dusk-30", "01", 3.0, -1.0),
    ("mist-06", "01", 0.6, -1.0),
    ("glareshield", "19", 0.6, -1.0),
    ("dusk-03", "01", 0.3, -1.0),
    ("barrettes-06", "01", 0.6, -1.0),
    ("high-step-15", "19", 1.5, -1.0),
    ("off-15", "19", 1.5, -1.0),
];

fn select_runway(h: &mut VerifyHarness, end: &str) -> Result<LandingRunwayGeometry, AppSimError> {
    let (id, airport) = builtin_airport_database()
        .by_code("KDOV")
        .ok_or_else(|| failure("KDOV"))?;
    let datum = h.rig.supervisor().vertical_datum();
    let graph = airport.to_flightbag_graph(datum);
    let index = graph
        .runway_ends
        .iter()
        .position(|r| r.designator.as_str() == end)
        .ok_or_else(|| failure(format!("KDOV {end}")))?;
    h.rig.supervisor_mut().set_free_airport(id, index);
    let runway = h
        .rig
        .supervisor()
        .active_landing_runway(None)
        .ok_or_else(|| failure("missing active runway"))?;
    assert_eq!(runway.designator.as_str(), end);
    assert!(matches!(runway.vgsi, VgsiSystem::Papi4 { .. }));
    assert!(runway.is_lighted() && runway.approach_lights.is_present());
    assert!(runway.has_centerline_lights);
    assert!(if end == "01" {
        runway.has_tdz_lights
    } else {
        runway.has_reil
    });
    Ok(runway)
}

fn position(
    h: &mut VerifyHarness,
    runway: &LandingRunwayGeometry,
    nm: f64,
) -> Result<(), AppSimError> {
    let threshold = position_to_geodetic(runway.threshold);
    let local = LocalFrame::at(&threshold);
    let (s, c) = runway.true_bearing_rad.sin_cos();
    let ahead = local.north() * c + local.east() * s;
    let distance = nm * 1852.0;
    let at = ecef_to_geodetic(geodetic_to_ecef(&threshold) - ahead * distance);
    let frame = LocalFrame::at(&at);
    let heading = ahead.dot(frame.east()).atan2(ahead.dot(frame.north()));
    // The offline catalog uses zero undulation. spawn_airborne_at always adds EGM96.
    let height = threshold.height_m + 15.0 + distance * runway.glidepath_rad.tan();
    h.flight.spawn_airborne_at(
        at.lat_deg(),
        at.lon_deg(),
        height - egm96_undulation_m(at.lat_rad, at.lon_rad),
        heading.to_degrees(),
    )?;
    Ok(())
}

fn capture(h: &mut VerifyHarness, dir: &Path, name: &str, sun_deg: f64) -> Result<(), AppSimError> {
    let mut camera = h.flight.display_camera(OperatorViewportMode::Cockpit)?;
    let up = LocalFrame::at(&ecef_to_geodetic(camera.pose.position_ecef)).up();
    if name == "glareshield" {
        camera.pose.position_ecef -= up * 0.10;
    } else if name == "barrettes-06" {
        // Reproject with a longer lens from the same eye, with no image resampling.
        camera.fov_y_rad = 8.0_f64.to_radians();
        camera.pose.orientation *= glam::DQuat::from_rotation_x(-3.0_f64.to_radians());
    }
    let nose = camera.pose.orientation * glam::DVec3::NEG_Z;
    let right = nose.cross(up).normalize();
    let (sin_e, cos_e) = sun_deg.to_radians().sin_cos();
    let sun = up * sin_e + right * cos_e;
    let mut sky = SkyFrame::fixed_sun(h.flight.world().body(), sun);
    if name == "mist-06" {
        sky.environment.weather.visibility_m = 2_500.0;
        sky.atmosphere.visibility_m = 2_500.0;
        sky.atmosphere.haze_density = 0.70;
    }
    let tower = match name {
        "high-step-15" => TowerLightingOverride::Step(5),
        "off-15" => TowerLightingOverride::Off,
        _ => TowerLightingOverride::Auto,
    };
    h.rig.airport_lighting.set_tower_override(tower);
    for _ in 0..12 {
        h.rig
            .prepare_frame(&h.gpu.queue, h.size_px, &h.flight, &camera, &sky, &[])?;
        poll_gpu(&h.gpu)?;
        h.gpu.check_device()?;
    }
    let maps = h
        .rig
        .maps()
        .ok_or_else(|| failure("missing physical scenery"))?;
    assert_eq!(maps.truth().otw_size(), h.size_px);
    let path = dir.join(format!("kdov-{name}.png"));
    h.draw_flight_overlay_to_png(&path)?;
    tracing::info!(path = %path.display(), "Saved runway approach");
    Ok(())
}
