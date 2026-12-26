//! Flies the tail radar north through the eye of the hurricane preset and
//! draws its console at several places on the way, one PNG each, into the
//! directory named on the command line.

use std::path::{Path, PathBuf};

use glam::DVec3;
use great_circle::{LatLon, Sphere};
use sim_atmosphere::AtmosphereField;
use sim_geo::{Geodetic, UtcTime};
use sim_radar::{
    OwnMotion, RadarError, RadarPlatform, TailControls, TailRadar, TailScreen, TailSpec, TailView,
};
use sim_rf::{OpenSea, RfError, RfScene};
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};
use sim_weather::{WeatherPreset, WeatherWorld};

/// Why the pictures could not be drawn.
#[derive(Debug, thiserror::Error)]
enum ConsoleError {
    #[error("usage: hurricane_console <output directory>")]
    Usage,
    #[error("the radar failed")]
    Radar(#[from] RadarError),
    #[error("writing {path} failed")]
    Write {
        path: PathBuf,
        #[source]
        source: image::ImageError,
    },
}

/// Height flown, metres.
const HEIGHT_M: f64 = 3_000.0;
/// Speed north, m/s.
const GROUND_SPEED_M_S: f64 = 120.0;
/// Where the run starts, metres north of the eye.
const FROM_M: f64 = -62.0e3;
/// When a picture is drawn, seconds into the run, with the name it goes by.
const VIEWS: [(u32, &str); 4] = [
    (240, "1_rain_bands"),
    (390, "2_eyewall"),
    (510, "3_eye"),
    (720, "4_far_side"),
];

fn main() -> Result<(), ConsoleError> {
    tracing_subscriber::fmt().init();
    let folder = PathBuf::from(std::env::args().nth(1).ok_or(ConsoleError::Usage)?);
    let utc = UtcTime::from_unix_seconds(1_441_000_000.0);
    let anchor = Geodetic::from_degrees(26.0, -76.0, 0.0);
    let air = WeatherWorld::from_preset(WeatherPreset::HurricaneEyewall, &anchor, utc);
    let mut radar = TailRadar::new(TailSpec::wp3d_tail(), 7)?;
    let mut screen = TailScreen::new(768)?;
    let mut busy = std::time::Duration::ZERO;
    for second in 0..=720_u32 {
        let flown_s = f64::from(second);
        let north_m = FROM_M + GROUND_SPEED_M_S * flown_s;
        let at = Sphere::EARTH.destination(LatLon::new(26.12, -75.82), 0.0, north_m);
        let position = Geodetic::from_degrees(at.lat_deg, at.lon_deg, HEIGHT_M);
        let velocity = DVec3::X * GROUND_SPEED_M_S;
        let now = utc.advanced_by(flown_s);
        let aboard = air.sample(&position, now).map_err(|source| RfError::Air {
            range_m: 0.0,
            height_m: HEIGHT_M,
            source,
        });
        let own = OwnMotion {
            velocity_ned_m_s: velocity,
            wind_ned_m_s: aboard.map_err(RadarError::from)?.wind_ned_m_s,
        };
        let platform = RadarPlatform {
            at: SimInstant::from_ticks_u128(u128::from(second) * u128::from(TICKS_PER_SECOND)),
            position,
            velocity_ned_m_s: velocity,
            heading_rad: 0.0,
            pitch_rad: 0.03,
            roll_rad: 0.0,
        };
        let scene = RfScene {
            air: &air,
            surface: &OpenSea,
            emitters: &[],
            utc: now,
        };
        let started = std::time::Instant::now();
        radar.advance(&platform, &own, scene)?;
        busy += started.elapsed();
        if let Some((_, name)) = VIEWS.iter().find(|(at, _)| *at == second) {
            let view = TailView {
                position,
                heading_deg: 0.0,
            };
            draw(&mut radar, &mut screen, &view, &folder.join(name))?;
            tracing::info!(name, winds = radar.winds().count(), ?busy, "console drawn");
        }
    }
    Ok(())
}

/// Draws the console at its usual range and drawn in close.
fn draw(
    radar: &mut TailRadar,
    screen: &mut TailScreen,
    view: &TailView,
    path: &Path,
) -> Result<(), ConsoleError> {
    for range_km in [20.0, 40.0] {
        radar.set_controls(TailControls {
            range_km,
            ..radar.controls()
        });
        let side = screen.size_px();
        let started = std::time::Instant::now();
        let picture = screen.draw(radar, view);
        let drawn = started.elapsed();
        let path = path.with_file_name(format!(
            "{}_{range_km}km.png",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
        image::save_buffer(&path, picture, side, side, image::ExtendedColorType::Rgba8)
            .map_err(|source| ConsoleError::Write { path, source })?;
        tracing::info!(range_km, ?drawn, "picture written");
    }
    Ok(())
}
