//! Scripted camera tracks across fixed weather near Dover. The camera can
//! traverse a whole deck quickly without changing the aircraft dynamics.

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

const TRACKS: &[Track] = &[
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
    Track {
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
        camera.fov_y_rad = 52_f64.to_radians();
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
        self.view.configure(h)?;
        let mut rig = SkyRig::new();
        let warmup = std::env::var("SIMULATE_VERIFY_FRAMES")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(48)
            .clamp(1, 480);
        let count = profile::sequence_length()?.unwrap_or(180);
        let name = self.view.name;
        let frozen = matches!(name, "cloud-hold" | "cloud-turn");
        let mut flicker = Flicker::default();
        for n in 0..warmup + count {
            let frame = n.saturating_sub(warmup);
            // Isolate the sampling sequence and camera rotation from cloud
            // advection. Only the still view permits direct pixel comparison.
            if frame > 0 && !frozen {
                View::advance(h)?;
            }
            let t = f64::from(frame) / f64::from(count.saturating_sub(1).max(1));
            let (camera, sun) = self.camera_at(h, t)?;
            h.rig.invalidate_chart();
            self.view
                .prepare_camera(h, &mut rig, n == 0, &camera, sun)?;
            poll_gpu(&h.gpu)?;
            h.gpu.check_device()?;
            if n >= warmup {
                let rgba = h.draw_flight_overlay_rgba()?;
                if name == "cloud-hold" {
                    flicker.record(&rgba);
                }
                save_png(&dir.join(format!("{name}-{frame:04}.png")), h.size_px, rgba)?;
            }
        }
        if let Some(rms) = flicker.rms() {
            let [w, h] = h.size_px;
            let summary = format!("size={w}x{h} frames={count} adjacent_luma_rms_8bit={rms:.4}\n");
            std::fs::write(dir.join("cloud-hold-rms.txt"), summary).map_err(|err| {
                AppSimError::Screenshot {
                    detail: err.to_string(),
                }
            })?;
        }
        Ok(())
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
