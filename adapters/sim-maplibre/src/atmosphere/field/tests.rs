use super::*;

fn test_frame() -> Result<SlotAtmosphereFrame, crate::MapAdapterError> {
    let stamp = crate::conformal_stamp_from_pose(
        sim_core::SimInstant::START,
        &sim_core::CameraPoseEcef {
            position_ecef: DVec3::X * 6_380_000.0,
            orientation: glam::DQuat::IDENTITY,
        },
        crate::symmetric_frustum(1.0, 1280, 720, 0.1, 100_000.0)?,
        0.0,
    )?;
    Ok(SlotAtmosphereFrame {
        stamp,
        size_px: [1280, 720],
        sun_enu: DVec3::Z,
        moon_enu: None,
        daylight: 1.0,
        sun_visible_fraction: 1.0,
        elapsed_s: 0.0,
        weather: crate::AtmosphereWeatherParams {
            cloud_cover: 0.5,
            ..Default::default()
        },
        flight: Default::default(),
        eye_in_cabin: false,
        atmosphere_enabled: true,
        prev_clip_from_curr_enu: crate::clip_from_anchor_enu(&stamp),
        reset_history: true,
        reset_exposure: false,
    })
}

#[test]
fn peak_extinction_has_finite_limits() {
    assert_eq!(peak_extinction(0.20), 0.10);
    for missing in [0.0, -0.1, f32::NAN, f32::INFINITY] {
        assert_eq!(peak_extinction(missing), 0.025);
    }
}

#[test]
fn tall_cumulus_is_denser_than_a_shallow_one_or_a_flat_layer() -> Result<(), crate::MapAdapterError>
{
    let mut frame = test_frame()?;
    frame.flight.cloud_count = 1;
    let mut peak = |kind, depth_m: f32| {
        frame.flight.clouds = [sim_render::CloudLayerRender {
            base_m: 1_000.0,
            top_m: 1_000.0 + depth_m,
            coverage: 0.4,
            extinction_per_m: 0.04,
            kind,
            ..Default::default()
        }; 4];
        let mut field = CloudFieldGpu::default();
        field.pack_layers(&frame);
        let [first, ..] = field.extinction;
        first
    };
    let shallow = peak(1, 300.0);
    let (humble, congestus) = (peak(1, 700.0), peak(1, 2_900.0));
    // A thin one keeps what the weather gives it.
    assert!((shallow - 0.043).abs() < 0.002, "{shallow}");
    assert!(humble > 1.5 * shallow, "{humble}");
    // Half the light is gone within seven metres of the face of a congestus.
    assert_eq!(congestus, 0.10);
    assert_eq!(peak(0, 2_900.0), 0.04);
    Ok(())
}

#[test]
fn packed_extinction_follows_valid_liquid_layers() -> Result<(), crate::MapAdapterError> {
    let mut frame = test_frame()?;
    let mut field = CloudFieldGpu::default();
    assert_eq!(field.pack_layers(&frame), 1);
    assert_eq!(field.extinction, [0.025, 0.0, 0.0, 0.0]);
    let layer = |kind, base_m, extinction_per_m| sim_render::CloudLayerRender {
        base_m,
        top_m: base_m + 800.0,
        coverage: 0.7,
        extinction_per_m,
        kind,
        ..Default::default()
    };
    frame.flight.cloud_count = 4;
    frame.flight.clouds = [
        layer(1, f32::NAN, 0.004),
        layer(0, 500.0, 0.05),
        layer(2, 2_000.0, 0.075),
        layer(3, 9_100.0, 0.000_08),
    ];
    let mut field = CloudFieldGpu::default();
    assert_eq!(field.pack_layers(&frame), 2);
    let [low, high, a, b] = field.extinction;
    assert!((low - 0.05).abs() < 1e-6 && (high - 0.075).abs() < 1e-6);
    assert_eq!((a, b), (0.0, 0.0));
    assert_eq!(field.state, [0.0, 0.0, 9_100.0, 9_900.0]);
    Ok(())
}

#[test]
fn shallow_eye_layer_is_independent_of_deck_slots_and_invalidates_history()
-> Result<(), crate::MapAdapterError> {
    let mut frame = test_frame()?;
    frame.weather.cloud_cover = 0.0;
    frame.flight.hurricane.active = true;
    frame.flight.hurricane.eyewall_radius_m = 20_000.0;
    frame.flight.hurricane.eye_cloud = Some(sim_render::CloudLayerRender {
        coverage: 0.68,
        base_m: 450.0,
        top_m: 1_850.0,
        extinction_per_m: 0.052,
        ..Default::default()
    });
    let mut field = CloudFieldGpu::default();
    assert_eq!(field.pack_layers(&frame), 0);
    assert_eq!(field.pack_storms(&frame), 0);
    assert_eq!(field.eye_cloud, [0.68, 450.0, 1_850.0, 0.052]);
    let clear = History {
        sun: DVec3::Z,
        ..History::default()
    };
    let cloudy = History {
        eye_cloud: field.eye_cloud,
        ..clear
    };
    assert!(cloudy.compatible(&cloudy));
    assert!(!cloudy.compatible(&clear));
    assert!(!clear.compatible(&cloudy));
    Ok(())
}

#[test]
fn cloud_history_rejects_large_changes_in_condensate() {
    let original = History {
        sun: DVec3::Z,
        decks: [
            [0.4, 900.0, 1500.0, 0.0],
            [0.7, 2000.0, 3500.0, 1.0],
            [0.0; 4],
            [0.0; 4],
        ],
        extinction: [0.05, 0.07, 0.0, 0.0],
        ..History::default()
    };
    let mut next = original;
    next.extinction = [0.051, 0.068, 0.0, 0.0];
    assert!(next.compatible(&original));
    next.extinction = [0.051, 0.030, 0.0, 0.0];
    assert!(!next.compatible(&original));
}

#[test]
fn forming_front_preserves_the_history_of_existing_decks() {
    let cu = [0.35, 1350.0, 2450.0, 1.0];
    let clear = [0.0; 4];
    let existing = History {
        sun: DVec3::Z,
        decks: [cu, clear, clear, clear],
        extinction: [0.076, 0.0, 0.0, 0.0],
        ..History::default()
    };
    let mut front = History {
        decks: [[0.001, 1100.0, 3600.0, 0.0], cu, clear, clear],
        extinction: [0.0001, 0.076, 0.0, 0.0],
        ..existing
    };
    assert!(existing.compatible(&front) && front.compatible(&existing));
    front.decks = [[0.15, 1100.0, 3600.0, 0.0], cu, clear, clear];
    assert!(!existing.compatible(&front) && !front.compatible(&existing));
    front.decks = [[0.001, 1100.0, 3600.0, 0.0], clear, clear, clear];
    assert!(!front.compatible(&existing));
}

#[test]
fn brief_window_interruption_requires_a_full_cloud_and_reflection_refresh()
-> Result<(), crate::MapAdapterError> {
    let mut frame = test_frame()?;
    let mut history = None;
    for (reset, age) in [(true, 0), (false, 1), (false, 2), (true, 0), (false, 1)] {
        frame.elapsed_s += 0.016;
        frame.reset_history = reset;
        let (clouds, can_reflect) = CloudFieldGpu::prepare(&frame, &mut history, [853, 480]);
        assert_eq!(can_reflect, age != 0);
        assert_eq!(clouds.sampling, [853, 480, age, u32::from(age != 0)]);
    }
    // Repeating the jitter sequence must not reset temporal blending.
    if let Some(last) = &mut history {
        last.history_frames = 4095;
    }
    let (clouds, can_reflect) = CloudFieldGpu::prepare(&frame, &mut history, [853, 480]);
    let [_, _, _, phase] = clouds.origin;
    assert_eq!(phase, 0.0);
    assert_eq!(clouds.sampling, [853, 480, 4096, 1]);
    assert!(can_reflect);
    Ok(())
}

#[test]
fn reject_teleports_wind_reversals_and_changed_cloud_layers() {
    let original = History {
        eye: DVec3::X * 6_373_500.0,
        sun: DVec3::Z,
        centers: [DVec3::X * 6_371_000.0, DVec3::ZERO, DVec3::ZERO],
        wind: Vec2::Y * 7.0,
        ..History::default()
    };
    let mut next = History {
        elapsed_s: 0.1,
        eye: original.eye + DVec3::Z * 32.0,
        ..original
    };
    assert!(next.compatible(&original));
    next.elapsed_s = -1.0;
    assert!(!next.compatible(&original));
    next.elapsed_s = 0.2;
    next.centers = [DVec3::Y * 6_371_000.0, DVec3::ZERO, DVec3::ZERO];
    assert!(!next.compatible(&original));
    next.centers = original.centers;
    next.wind = -original.wind;
    assert!(!next.compatible(&original));
    next.wind = original.wind;
    next.cirrus = 0.8;
    assert!(!next.compatible(&original));
}

#[test]
fn march_mode_follows_current_volumes_at_weather_transitions() -> Result<(), crate::MapAdapterError>
{
    let mut frame = test_frame()?;
    frame.reset_history = false;
    let mut history = None;
    let mut selection = |frame: &SlotAtmosphereFrame| {
        CloudFieldGpu::prepare(frame, &mut history, [640, 360]);
        history.map(|current| current.march_mode)
    };
    // Legacy weather fills one deck. A cirrus veil has its own integrator.
    assert_eq!(selection(&frame), Some(MarchMode::Cumuliform));
    frame.weather.cloud_cover = 0.0;
    frame.weather.cirrus_cover = 0.4;
    assert_eq!(selection(&frame), Some(MarchMode::General));
    frame.flight.hurricane.active = true;
    assert_eq!(selection(&frame), Some(MarchMode::Cyclone));
    frame.flight.storm_count = 1;
    assert_eq!(selection(&frame), Some(MarchMode::General));
    frame.flight.storm_count = 0;
    frame.flight.hurricane.active = false;
    let layer = |kind, coverage| sim_render::CloudLayerRender {
        coverage,
        kind,
        base_m: 900.0,
        top_m: 2_400.0,
        ..Default::default()
    };
    frame.flight.clouds = [layer(3, 0.4), layer(0, 0.0), layer(1, 0.6), layer(0, 0.8)];
    frame.flight.cloud_count = 3;
    assert_eq!(selection(&frame), Some(MarchMode::Cumuliform));
    frame.flight.cloud_count = 4;
    assert_eq!(selection(&frame), Some(MarchMode::General));
    frame.flight.cloud_count = 3;
    frame.flight.hurricane.active = true;
    assert_eq!(selection(&frame), Some(MarchMode::General));
    frame.flight.hurricane.active = false;
    frame.flight.storm_count = 1;
    assert_eq!(selection(&frame), Some(MarchMode::General));
    frame.flight.storm_count = 0;
    assert_eq!(selection(&frame), Some(MarchMode::Cumuliform));
    frame.flight.clouds = [layer(0, 0.7); 4];
    frame.flight.cloud_count = 1;
    assert_eq!(selection(&frame), Some(MarchMode::Stratiform));
    frame.flight.clouds = [layer(2, 0.7); 4];
    assert_eq!(selection(&frame), Some(MarchMode::General));
    frame.atmosphere_enabled = false;
    assert_eq!(selection(&frame), None);
    Ok(())
}

#[test]
fn changing_quality_restarts_accumulation_even_when_cloud_dimensions_match() {
    let size = [1920, 1080];
    let high = History {
        sun: DVec3::Z,
        quality: AtmosphereQuality::High,
        ..History::default()
    };
    let compact = History {
        quality: AtmosphereQuality::Compact,
        ..high
    };
    assert_eq!(
        cloud_resolution(size, high.quality),
        cloud_resolution(size, compact.quality)
    );
    assert!(high.compatible(&high));
    assert!(!compact.compatible(&high));
    assert!(!high.compatible(&compact));
}

#[test]
fn the_accumulated_picture_is_as_fine_as_the_view_up_to_full_hd() {
    let high = AtmosphereQuality::High;
    assert_eq!(history_resolution([1280, 720], high), [1280, 720]);
    assert_eq!(history_resolution([1920, 1080], high), [1920, 1080]);
    assert_eq!(history_resolution([2560, 1440], high), [1920, 1080]);
    // Views that trace this many rays already gain nothing from a history of their own.
    let huge = [5120, 2880];
    assert_eq!(history_resolution(huge, high), cloud_resolution(huge, high));
    let compact = AtmosphereQuality::Compact;
    let size = [1280, 720];
    assert_eq!(
        history_resolution(size, compact),
        cloud_resolution(size, compact)
    );
}

#[test]
fn air_without_its_clouds_leaves_nothing_to_march() -> Result<(), crate::MapAdapterError> {
    let mut cloudy = test_frame()?;
    cloudy.weather.cirrus_cover = 0.4;
    cloudy.weather.precipitation = 0.7;
    cloudy.flight.cloud_count = 1;
    cloudy.flight.clouds = [sim_render::CloudLayerRender {
        base_m: 1_000.0,
        top_m: 2_000.0,
        coverage: 0.8,
        ..cloudy.flight.clouds[0]
    }; 4];
    cloudy.flight.storm_count = 1;
    cloudy.flight.hurricane.active = true;
    cloudy.flight.overcast_ambient_dim = 0.5;
    let mut history = None;
    let _ = CloudFieldGpu::prepare(&cloudy, &mut history, [640, 360]);
    assert!(history.is_some());

    let clear = cloudy.without_clouds();
    let _ = CloudFieldGpu::prepare(&clear, &mut history, [640, 360]);
    assert!(
        history.is_none(),
        "the cloud passes run only with a history"
    );
    assert_eq!(clear.flight.overcast_ambient_dim, 0.0);
    assert_eq!(clear.weather.precipitation, 0.7, "rain can still be drawn");
    Ok(())
}
