use super::slots::{SlotPlan, TruthSlotMask, plan_slots};

#[test]
fn otw_only_never_plans_the_sensor() {
    let plan = plan_slots(TruthSlotMask::OTW_ONLY, true, true, true);
    assert_eq!(
        plan,
        SlotPlan {
            otw: true,
            stereo: true,
            sensor: false
        }
    );
}

#[test]
fn sensor_only_skips_otw_and_stereo() {
    let plan = plan_slots(TruthSlotMask::SENSOR_ONLY, true, true, true);
    assert_eq!(
        plan,
        SlotPlan {
            otw: false,
            stereo: false,
            sensor: true
        }
    );
}

#[test]
fn both_requires_stamps() {
    let plan = plan_slots(TruthSlotMask::BOTH, false, true, false);
    assert_eq!(
        plan,
        SlotPlan {
            otw: false,
            stereo: false,
            sensor: false
        }
    );
    let plan = plan_slots(TruthSlotMask::BOTH, true, false, true);
    assert_eq!(
        plan,
        SlotPlan {
            otw: true,
            stereo: false,
            sensor: true
        }
    );
}

#[test]
fn invalid_stars_are_dropped() {
    use glam::DVec3;

    use super::celestial::{CelestialStar, to_maplibre_stars};

    let good = CelestialStar {
        direction_ecef: DVec3::X,
        v_mag: 1.0,
        srgb: [1.0, 0.9, 0.8],
    };
    let stars = [
        good,
        CelestialStar {
            direction_ecef: DVec3::ZERO,
            ..good
        },
        CelestialStar {
            srgb: [2.0, 0.0, 0.0],
            ..good
        },
        CelestialStar {
            v_mag: f32::NAN,
            ..good
        },
    ];
    let converted = to_maplibre_stars(&stars);
    assert_eq!(converted.len(), 1);
    assert_eq!(converted.first().map(|s| s.magnitude()), Some(1.0));
}

fn low_ownship(position: sim_geo::Geodetic) -> super::AircraftInstance {
    use maplibre::{
        coords::LatLon,
        headless::{AltitudeReference, Placement3d, ViewSlotMask},
    };
    super::AircraftInstance {
        placement: Placement3d {
            position: LatLon::new(position.lat_deg(), position.lon_deg()),
            altitude_meters: 2.75,
            altitude_reference: AltitudeReference::AboveMsl,
            orientation: crate::orientation_from_ned_body_quat(glam::DQuat::IDENTITY),
            view_mask: ViewSlotMask::ALL,
        },
        articulation: Default::default(),
        ownship: true,
        ground_height_m: None,
        model_id: None,
    }
}

fn shore_scene() -> Result<super::TruthSceneMap, Box<dyn std::error::Error>> {
    use super::*;
    use crate::{
        SceneryEndpoints,
        tests::gpu::{sample_scenery_and_runtime_at, validation_gpu},
        truth_real_world_style,
    };

    let (mut scenery, _, runtime) = sample_scenery_and_runtime_at(validation_gpu()?, 0.0);
    // A slope north of the shore exercises terrain casters with zero tree instances.
    let tile = OsmWaterManager::TEST_TILE;
    let heights = (0..64 * 64)
        .map(|i| f64::from((31 - i / 64).max(0)) * 8.0)
        .collect();
    scenery.insert_elevation(
        tile,
        sim_scenery::TerrariumTile::from_heights(64, 64, heights)?,
    )?;
    let mut truth = TruthSceneMap::new(
        &runtime,
        truth_real_world_style(&SceneryEndpoints::catalog(tile.zoom, 0))?,
        TruthSceneConfig {
            otw_size: [96, 72],
            stereo_otw: true,
            sensor_size: [64, 48],
            ..Default::default()
        },
        Arc::new(UsdAircraftAsset::embedded_c172s_n172sp()?),
    )?;
    truth.supply_dem_synchronously(&scenery)?;
    truth.set_atmosphere(true);
    truth.set_atmosphere_weather(AtmosphereWeatherParams {
        cloud_cover: 0.6,
        ..Default::default()
    });
    truth.set_water_weather(WaterWeatherParams {
        wind_speed_m_s: 14.0,
        ..Default::default()
    });
    truth.set_sun_direction_ecef(DVec3::new(0.3, -0.6, 0.8))?;
    Ok(truth)
}

#[test]
fn sensor_submissions_leave_both_eyes_and_their_cloud_history_independent()
-> Result<(), Box<dyn std::error::Error>> {
    use super::*;
    use crate::atmosphere::gpu::AtmosphereState;
    use crate::{conformal_stamp_from_vehicle, symmetric_frustum, tests::sample_vehicle_at};
    use sim_core::{CameraMount, SimInstant};

    let mut truth = shore_scene()?;
    let eyes = [truth.otw_slot, truth.otw_right_slot.ok_or("right eye")?];
    let vehicle = sample_vehicle_at(39.0, -75.5, 600.0, glam::DQuat::IDENTITY);
    let stamp = |offset: f64, [w, h]: [u32; 2]| {
        conformal_stamp_from_vehicle(
            SimInstant::START,
            &vehicle,
            &CameraMount::forward_nose(DVec3::Y * offset),
            DVec3::ZERO,
            symmetric_frustum(1.0, w, h, 0.5, 250_000.0)?,
            0.0,
        )
    };
    let frame = TruthSceneFrame {
        timestamp: Duration::ZERO,
        otw_stamp: Some(stamp(-0.032, truth.otw_size)?),
        stereo_right_stamp: Some(stamp(0.032, truth.otw_size)?),
        sensor_stamp: Some(stamp(0.0, truth.sensor_size)?),
        extra_camera_slots: &[],
        entities: &[],
        aircraft: &[],
        ownship_camera_roles: &[],
        polar_runway: None,
    };
    // Alternating cloud history buffers advance once per compatible OTW draw.
    for (ms, mask, valid, buffer) in [
        (16, TruthSlotMask::OTW_ONLY, false, 0),
        (32, TruthSlotMask::BOTH, true, 1),
        (48, TruthSlotMask::SENSOR_ONLY, true, 1),
        (64, TruthSlotMask::OTW_ONLY, true, 0),
    ] {
        truth.render_frame_slots(
            TruthSceneFrame {
                timestamp: Duration::from_millis(ms),
                ..frame
            },
            mask,
        )?;
        let atmosphere = truth.atmosphere_slots.try_borrow()?;
        let scenery = truth.water_slots.try_borrow()?;
        let gpu = truth
            .map
            .context()
            .world
            .resources
            .get::<AtmosphereState>()
            .and_then(|state| state.gpu.as_ref())
            .ok_or("atmosphere GPU")?;
        assert!(!atmosphere.contains_key(&truth.sensor_slot));
        assert!(!scenery.contains_key(&truth.sensor_slot));
        assert!(!gpu.slots.contains_key(&truth.sensor_slot));
        for eye in eyes {
            assert_eq!(atmosphere.contains_key(&eye), mask.otw);
            assert_eq!(scenery.contains_key(&eye), mask.otw);
            let target = gpu.slots.get(&eye).ok_or("eye cloud target")?;
            assert_eq!(
                (target.history_valid, target.history_write_idx),
                (valid, buffer)
            );
        }
    }
    let sensor = truth.sensor_color_view().ok_or("sensor view")?.clone();
    truth.invalidate_window_history();
    assert_eq!(truth.sensor_color_view(), Some(&sensor));
    assert_eq!(
        truth.last_sensor_stamp().map(|s| s.projection_fingerprint),
        frame.sensor_stamp.map(|s| s.projection_fingerprint)
    );
    Ok(())
}

#[test]
fn validate_stereo_shore_spray_mirror_history_and_resize() -> Result<(), Box<dyn std::error::Error>>
{
    use super::*;
    use crate::{conformal_stamp_from_vehicle, symmetric_frustum, tests::sample_vehicle_at};
    use sim_core::{CameraMount, SimInstant};

    let mut truth = shore_scene()?;
    let roles = [(truth.otw_slot, SlotCameraRole::CockpitInterior)];
    let mut resident = None;
    for (bridge, width, height, start) in [(true, 96, 72, 0), (false, 121, 87, 80)] {
        truth.resize_otw(width, height)?;
        let anchor = truth
            .water_manager
            .try_borrow_mut()?
            .install_test_shore(bridge)?;
        let vehicle = sample_vehicle_at(
            anchor.lat_deg(),
            anchor.lon_deg(),
            3.15,
            glam::DQuat::IDENTITY,
        );
        let frustum = symmetric_frustum(1.0, width, height, 0.5, 250_000.0)?;
        let eye = |offset| {
            conformal_stamp_from_vehicle(
                SimInstant::START,
                &vehicle,
                &CameraMount::forward_nose(DVec3::Y * offset),
                DVec3::ZERO,
                frustum,
                0.0,
            )
        };
        let aircraft = [low_ownship(anchor)];
        // Upload, consume both cloud histories, then repeat a paused frame.
        for ms in [16, 32, 48, 64, 64] {
            truth.render_frame(TruthSceneFrame {
                timestamp: Duration::from_millis(start + ms),
                otw_stamp: Some(eye(-0.032)?),
                stereo_right_stamp: Some(eye(0.032)?),
                sensor_stamp: None,
                extra_camera_slots: &[],
                entities: &[],
                aircraft: &aircraft,
                ownship_camera_roles: &roles,
                polar_runway: None,
            })?;
        }
        let tex = truth.otw_color_texture().ok_or("missing stereo target")?;
        assert_eq!([tex.width(), tex.height()], [width, height]);
        let world = &truth.map.context().world;
        crate::water::check_stereo_water(world, bridge)?;
        let meshes = crate::landscape::check_stereo_relief(world)?;
        if let Some(previous) = resident.replace(meshes.clone()) {
            assert_eq!(previous, meshes);
        }
    }
    Ok(())
}
