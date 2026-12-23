//! Scripted camera tracks near Dover. Only an explicit live climb requests
//! the current station report. Camera motion is independent of the aircraft.

use crate::gallery::save_png;

use super::{
    AppSimError, Camera, CameraPose, DVec3, Geodetic, LocalFrame, OperatorViewportMode, Path,
    SkyRig, VerifyHarness, View, WeatherPreset, poll_gpu, profile,
};

pub(super) struct Track {
    view: View,
    start_en_m: [f64; 2],
    forward_m: f64,
    rise_m: f64,
    yaw_delta: f64,
    pitch_delta: f64,
    bank_deg: [f64; 2],
}

const DAY: View = View {
    name: "cloud-pass",
    location: [39.13, -75.47, 1_960.0],
    heading_deg: 90.0,
    depression_deg: 7.0,
    sun_deg: [52.0, 32.0],
    weather: WeatherPreset::FairWeatherCumulus,
};

const FIXED: Track = Track {
    view: DAY,
    start_en_m: [0.0; 2],
    forward_m: 0.0,
    rise_m: 0.0,
    yaw_delta: 0.0,
    pitch_delta: 0.0,
    bank_deg: [0.0; 2],
};

const HOLD: Track = Track {
    view: View {
        name: "cloud-hold",
        location: [39.13, -75.47, 1_620.0],
        heading_deg: 224.0,
        depression_deg: -12.0,
        sun_deg: [27.0, 25.0],
        ..DAY
    },
    ..FIXED
};

const METAR_CLIMB: Track = Track {
    view: View {
        name: "metar-climb",
        location: [39.13, -75.47, 490.0],
        heading_deg: 224.0,
        depression_deg: 5.0,
        sun_deg: [35.0, 28.0],
        weather: WeatherPreset::ClearIsa,
    },
    forward_m: 1_120.0,
    rise_m: 2_050.0,
    pitch_delta: -6.0,
    ..FIXED
};

// At +10 degrees this line of sight crosses the 1.1–2.8 km deck from
// 2.4 to 12.2 km. Side lighting exposes horizontal terraces on the flank.
const FLANK: Track = Track {
    view: View {
        name: "flank-high",
        location: [39.13, -75.47, 680.0],
        heading_deg: 264.0,
        depression_deg: -10.0,
        sun_deg: [85.0, 28.0],
        weather: WeatherPreset::Custom,
    },
    forward_m: 135.0,
    yaw_delta: 9.0,
    pitch_delta: 2.0,
    bank_deg: [0.0, 14.0],
    ..FIXED
};

const TRACKS: &[Track] = &[
    FLANK,
    Track {
        view: View {
            name: "flank-compact",
            ..FLANK.view
        },
        ..FLANK
    },
    Track {
        start_en_m: [-1_150.0, -1_090.0],
        forward_m: 2_450.0,
        rise_m: 90.0,
        ..FIXED
    },
    Track {
        view: View {
            name: "sunset-pass",
            location: [39.13, -75.47, 2_130.0],
            depression_deg: 4.0,
            sun_deg: [-20.0, 1.7],
            ..DAY
        },
        start_en_m: [-780.0, -1_120.0],
        forward_m: 1_590.0,
        ..FIXED
    },
    METAR_CLIMB,
    // Start low enough to see the approach to a 500 ft ceiling. Keep
    // the heading, sunlight and final height of the fixed report check.
    Track {
        view: View {
            name: "live-climb",
            location: [39.13, -75.47, 100.0],
            ..METAR_CLIMB.view
        },
        rise_m: 2_440.0,
        ..METAR_CLIMB
    },
    Track {
        view: View {
            name: "rain-descent",
            location: [39.13, -75.47, 3_500.0],
            heading_deg: 224.0,
            depression_deg: 10.0,
            sun_deg: [45.0, 34.0],
            weather: WeatherPreset::OvercastRain,
        },
        forward_m: 1_440.0,
        rise_m: -3_320.0,
        pitch_delta: -3.0,
        ..FIXED
    },
    // Cross the 35–450 m layer from surface fog to its sunlit top.
    Track {
        view: View {
            name: "fog-breakout",
            location: [39.13, -75.47, 25.0],
            heading_deg: 128.0,
            depression_deg: -3.0,
            sun_deg: [42.0, 19.0],
            weather: WeatherPreset::LowIfrFog,
        },
        forward_m: 2_100.0,
        rise_m: 830.0,
        pitch_delta: -15.0,
        ..FIXED
    },
    // Look across the downwind anvil from above the lower cumulus layer.
    // Its centre is 38 km from the scenario anchor on bearing 066°.
    Track {
        view: View {
            name: "tower-profile",
            location: [39.13, -75.47, 5_800.0],
            heading_deg: 156.0,
            depression_deg: 0.0,
            sun_deg: [-71.0, 33.0],
            weather: WeatherPreset::ClearIsa,
        },
        start_en_m: [24_500.0, 38_280.0],
        forward_m: 7_500.0,
        rise_m: 1_200.0,
        pitch_delta: -3.0,
        ..FIXED
    },
    // After dark only the storm's own lightning shows its shape.
    Track {
        view: View {
            name: "storm-night",
            location: [39.13, -75.47, 1_500.0],
            heading_deg: 156.0,
            depression_deg: -6.0,
            sun_deg: [-71.0, -16.0],
            weather: WeatherPreset::ClearIsa,
        },
        start_en_m: [24_500.0, 38_280.0],
        ..FIXED
    },
    Track {
        view: View {
            name: "twilight-bank",
            location: [39.13, -75.47, 650.0],
            heading_deg: 224.0,
            depression_deg: -36.0,
            sun_deg: [32.0, 1.7],
            ..DAY
        },
        forward_m: 240.0,
        rise_m: 180.0,
        yaw_delta: 5.0,
        pitch_delta: 22.0,
        bank_deg: [26.0, -8.0],
        ..FIXED
    },
    // Cross the eye above the shallow clouds, panning from a side-lit
    // wall to its sunlit turrets. Keep the opening and the low tops in view.
    Track {
        view: View {
            name: "eye-tour",
            location: [38.92, -75.20, 3_250.0],
            heading_deg: 219.0,
            depression_deg: -6.0,
            sun_deg: [-81.0, 53.0],
            weather: WeatherPreset::ClearIsa,
        },
        forward_m: 1_500.0,
        yaw_delta: 36.0,
        pitch_delta: 5.0,
        ..FIXED
    },
    // Opposite lighting isolates the bright inner rim from the shaded
    // wall. A fixed camera lets cloud motion be inspected independently.
    Track {
        view: View {
            name: "eye-rim",
            location: [38.92, -75.20, 3_150.0],
            heading_deg: 219.0,
            depression_deg: -10.0,
            sun_deg: [107.0, 39.0],
            weather: WeatherPreset::ClearIsa,
        },
        ..FIXED
    },
    HOLD,
    Track {
        view: View {
            name: "cloud-turn",
            ..HOLD.view
        },
        yaw_delta: 30.0,
        ..HOLD
    },
];

/// Tracks use the regular weather capture pipeline and explicit scene selection.
pub(super) fn find(name: &str) -> Option<&'static Track> {
    TRACKS.iter().find(|t| t.view.name == name)
}

impl Track {
    /// Whether the sampling audit keeps the weather and aircraft clock fixed.
    pub(super) fn frozen(&self) -> bool {
        self.view.is_flank() || matches!(self.view.name, "cloud-hold" | "cloud-turn")
    }

    // Hold the first quarter for parity comparisons, then translate, pitch
    // and bank through the same cloud. Timed runs follow the identical path.
    fn hold_frames(&self, count: u32) -> u32 {
        if self.view.is_flank() { count / 4 } else { 0 }
    }

    fn progress(&self, frame: u32, count: u32) -> f64 {
        let hold = self.hold_frames(count);
        let travel = count.saturating_sub(hold + 1).max(1);
        f64::from(frame.saturating_sub(hold)) / f64::from(travel)
    }

    /// Prepare the same scripted frame for capture or timed submission.
    pub(super) fn prepare(
        &self,
        h: &mut VerifyHarness,
        rig: &mut SkyRig,
        first: bool,
        frame: u32,
        count: u32,
    ) -> Result<(), AppSimError> {
        let (camera, sun) = self.camera_at(h, self.progress(frame, count))?;
        h.rig.invalidate_chart();
        self.view.prepare_camera(h, rig, first, &camera, sun)
    }

    fn camera_at(&self, h: &VerifyHarness, t: f64) -> Result<(Camera, DVec3), AppSimError> {
        let [lat, lon, msl] = self.view.location;
        let mut geo = Geodetic::from_degrees(lat, lon, msl);
        geo.height_m += h
            .flight
            .world_surface()
            .geoid_undulation_m(geo.lat_rad, geo.lon_rad);
        let local = LocalFrame::at(&geo);
        let direction = |az: f64, el: f64| {
            let (sa, ca) = az.to_radians().sin_cos();
            let (se, ce) = el.to_radians().sin_cos();
            (local.east() * sa + local.north() * ca) * ce + local.up() * se
        };
        let heading = self.view.heading_deg;
        let [east, north] = self.start_en_m;
        let eye = sim_geo::geodetic_to_ecef(&geo)
            + local.east() * east
            + local.north() * north
            + direction(heading, 0.0) * (self.forward_m * t)
            + local.up() * (self.rise_m * t);
        let forward = direction(
            heading + self.yaw_delta * t,
            -self.view.depression_deg + self.pitch_delta * t,
        );
        let [start, end] = self.bank_deg;
        let bank = start + (end - start) * t;
        let mut camera = h.flight.display_camera(OperatorViewportMode::Chase)?;
        camera.pose = CameraPose::looking(eye, forward, local.up());
        camera.pose.orientation *= glam::DQuat::from_rotation_z(-bank.to_radians());
        let fov_y_deg: f64 = if self.view.is_flank() {
            34.0
        } else if matches!(self.view.name, "eye-tour" | "eye-rim") {
            64.0
        } else {
            52.0
        };
        camera.fov_y_rad = fov_y_deg.to_radians();
        let [az, el] = self.view.sun_deg;
        Ok((camera, direction(heading + az, el)))
    }

    /// Render at 30 Hz without resetting the temporal buffers between samples.
    pub(super) fn draw(&self, h: &mut VerifyHarness, dir: &Path) -> Result<(), AppSimError> {
        if h.rig.supervisor().viewport_mode() == OperatorViewportMode::Cockpit {
            return Err(AppSimError::Screenshot {
                detail: "scripted tracks require a free camera. Use cloud-entry for a cockpit pass"
                    .to_owned(),
            });
        }
        self.view.configure_capture(h, dir)?;
        let mut rig = SkyRig::new();
        let warmup = std::env::var("SIMULATE_VERIFY_FRAMES")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(48)
            .clamp(1, 480);
        let flank = self.view.is_flank();
        let count = profile::sequence_length()?.unwrap_or(if flank { 1 } else { 180 });
        let name = self.view.name;
        let hold = std::env::var_os("SIMULATE_VERIFY_HOLD_AT")
            .map(|v| parse_hold_frame(&v.to_string_lossy(), count))
            .transpose()?;
        // Advance the weather to the chosen instant before building history.
        // Only the sampling sequence should change during this exposure.
        if let Some(index) = hold
            && !self.frozen()
        {
            for _ in 0..index {
                View::advance(h)?;
            }
        }
        let samples = if hold.is_some() { 64 } else { count };
        let stem = hold.map_or_else(|| name.to_owned(), |i| format!("{name}-hold-{i:04}"));
        let mut flicker = Flicker::default();
        for n in 0..warmup + samples {
            if n == warmup && profile::enabled() {
                return profile::measure(&self.view, h, &mut rig, dir);
            }
            let frame = n.saturating_sub(warmup);

            // Isolate the sampling sequence and camera rotation from cloud
            // advection. Only the still view permits direct pixel comparison.
            if frame > 0 && !self.frozen() && hold.is_none() {
                View::advance(h)?;
            }
            self.prepare(h, &mut rig, n == 0, hold.unwrap_or(frame), count)?;
            poll_gpu(&h.gpu)?;
            h.gpu.check_device()?;
            if n >= warmup {
                let rgba = h.draw_flight_overlay_rgba()?;
                if name == "cloud-hold"
                    || hold.is_some()
                    || (flank && frame <= self.hold_frames(count))
                {
                    flicker.record(&rgba);
                }
                save_png(&dir.join(format!("{stem}-{frame:04}.png")), h.size_px, rgba)?;
            }
        }
        if let Some(rms) = flicker.rms() {
            let [w, h] = h.size_px;
            let frames = if flank && hold.is_none() {
                self.hold_frames(count) + 1
            } else {
                samples
            };
            let summary = format!("size={w}x{h} frames={frames} adjacent_luma_rms_8bit={rms:.4}\n");
            std::fs::write(dir.join(format!("{stem}-rms.txt")), summary).map_err(|err| {
                AppSimError::Screenshot {
                    detail: err.to_string(),
                }
            })?;
        }
        Ok(())
    }
}

#[test]
fn only_the_explicit_live_climb_uses_a_station_on_a_scripted_track() -> Result<(), &'static str> {
    let live = find("live-climb").ok_or("missing live climb")?;
    let fixed = find("metar-climb").ok_or("missing fixed climb")?;
    for track in TRACKS {
        assert_eq!(
            track.view.requires_station(),
            track.view.name == "live-climb"
        );
    }
    let [lat, lon, start] = live.view.location;
    let [ref_lat, ref_lon, ref_start] = fixed.view.location;
    assert_eq!((lat, lon), (ref_lat, ref_lon));
    assert!(start < 150.0);
    assert_eq!(start + live.rise_m, ref_start + fixed.rise_m);
    assert_eq!(live.view.sun_deg, fixed.view.sun_deg);
    Ok(())
}

#[test]
fn flank_views_share_the_oblique_cumulus_column_at_both_budgets() -> Result<(), &'static str> {
    use sim_maplibre::AtmosphereQuality::{Compact, High};
    for (name, tier) in [("flank-high", High), ("flank-compact", Compact)] {
        let track = find(name).ok_or("missing cumulus flank track")?;
        let view = &track.view;
        assert_eq!(view.quality(High), tier);
        assert_eq!(view.quality(Compact), tier);
        assert_eq!(view.location, FLANK.view.location);
        assert_eq!(view.weather, WeatherPreset::Custom);
        assert_eq!(view.depression_deg, -10.0);
        assert!(track.frozen());
        assert_eq!(track.progress(0, 1), 0.0);
        assert_eq!(track.progress(30, 120), 0.0);
        assert!(track.progress(31, 120) > 0.0);
        assert_eq!(track.progress(119, 120), 1.0);
        let [_, _, msl] = view.location;
        assert_eq!(msl, 680.0);
        let column = view.custom_weather();
        let rise = -view.depression_deg.to_radians().sin();
        let entry = (f64::from(column.cloud_base_ft) * 0.3048 - msl) / rise;
        let end = entry + f64::from(column.cloud_thickness_ft) * 0.3048 / rise;
        assert!(entry < 3_000.0 && end > 12_000.0);
    }
    Ok(())
}

fn parse_hold_frame(value: &str, count: u32) -> Result<u32, AppSimError> {
    value
        .parse::<u32>()
        .ok()
        .filter(|&i| i < count)
        .ok_or_else(|| AppSimError::Screenshot {
            detail: format!("SIMULATE_VERIFY_HOLD_AT must be a zero-based index below {count}"),
        })
}

#[test]
fn hold_uses_the_original_track_length() {
    assert_eq!(parse_hold_frame("0", 1).ok(), Some(0));
    assert_eq!(parse_hold_frame("235", 300).ok(), Some(235));
    assert_eq!(parse_hold_frame("299", 300).ok(), Some(299));
    for value in ["300", "-1", "1.5", ""] {
        assert!(parse_hold_frame(value, 300).is_err());
    }
}

// Compute RMS over all consecutive pixel pairs before video compression.
// Only the frozen shot permits separating sampling noise from real motion.
#[derive(Default)]
struct Flicker {
    previous: Vec<f32>,
    sum_squared: f64,
    pairs: u64,
}

impl Flicker {
    fn record(&mut self, rgba: &[u8]) {
        let luma = rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, _]| {
            0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)
        });
        if self.previous.is_empty() {
            self.previous.extend(luma);
            return;
        }
        for (prev, next) in self.previous.iter_mut().zip(luma) {
            let change = f64::from(*prev - next);
            self.sum_squared += change * change;
            *prev = next;
        }
        self.pairs += self.previous.len() as u64;
    }

    fn rms(&self) -> Option<f64> {
        (self.pairs > 0).then(|| (self.sum_squared / self.pairs as f64).sqrt())
    }
}

#[test]
fn hold_measures_luma_per_adjacent_pixel_and_ignores_alpha() {
    let mut measure = Flicker::default();
    measure.record(&[0; 8]);
    assert_eq!(measure.rms(), None);
    measure.record(&[4, 4, 4, 255, 0, 0, 0, 255]);
    measure.record(&[4, 4, 4, 0, 0, 0, 0, 0]);
    assert!(measure.rms().is_some_and(|v| (v - 2.0).abs() < 1e-5));
}
