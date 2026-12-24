//! Draws the scope of a radar flown around the hurricane preset, one PNG for
//! each place and antenna tilt, into the directory named on the command line.

use std::path::PathBuf;

use glam::DVec3;
use sim_geo::{Geodetic, UtcTime};
use sim_radar::{
    PpiScreen, PpiStyle, RadarControls, RadarError, RadarPlatform, RadarSpec, ScopeUp, WeatherRadar,
};
use sim_rf::{OpenSea, RfScene};
use sim_spacetime::{SimInstant, TICKS_PER_SECOND};
use sim_weather::{WeatherPreset, WeatherWorld};

/// Why the pictures could not be drawn.
#[derive(Debug, thiserror::Error)]
enum ScopeError {
    #[error("usage: hurricane_scope <output directory>")]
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

/// One picture: where the aircraft is and how the panel is set.
struct View {
    name: &'static str,
    /// Metres north and east of the eye.
    from_eye_m: [f64; 2],
    tilt_deg: f64,
    range_nm: f64,
    gain_db: f64,
}

const fn view(
    name: &'static str,
    from_eye_m: [f64; 2],
    [tilt_deg, range_nm, gain_db]: [f64; 3],
) -> View {
    View {
        name,
        from_eye_m,
        tilt_deg,
        range_nm,
        gain_db,
    }
}

const OUTSIDE_M: [f64; 2] = [-90.0e3, 40.0e3];
const VIEWS: [View; 8] = [
    view("1_approach", OUTSIDE_M, [1.0, 80.0, 0.0]),
    view("2_eyewall", [-24.0e3, 0.0], [1.0, 80.0, 0.0]),
    view("3_eye", [0.0, 0.0], [1.0, 80.0, 0.0]),
    view("4_eye_close", [0.0, 0.0], [1.0, 25.0, 0.0]),
    view("5_tilt_down", OUTSIDE_M, [-3.0, 80.0, 0.0]),
    view("6_tilt_up", OUTSIDE_M, [7.0, 80.0, 0.0]),
    view("7_far", [-250.0e3, -60.0e3], [1.0, 200.0, 0.0]),
    view("8_gain", OUTSIDE_M, [1.0, 80.0, 30.0]),
];

/// Height flown, metres.
const HEIGHT_M: f64 = 3_000.0;
/// Speed north, m/s.
const GROUND_SPEED_M_S: f64 = 110.0;

fn main() -> Result<(), ScopeError> {
    tracing_subscriber::fmt().init();
    let folder = PathBuf::from(std::env::args().nth(1).ok_or(ScopeError::Usage)?);
    let utc = UtcTime::from_unix_seconds(1_441_000_000.0);
    let anchor = Geodetic::from_degrees(26.0, -76.0, 0.0);
    let air = WeatherWorld::from_preset(WeatherPreset::HurricaneEyewall, &anchor, utc);
    let mut screen = PpiScreen::new(PpiStyle::default())?;
    for View {
        name,
        from_eye_m: [north_m, east_m],
        tilt_deg,
        range_nm,
        gain_db,
    } in VIEWS
    {
        let mut radar = WeatherRadar::new(RadarSpec::wp3d_lower_fuselage(), 7)?;
        radar.set_controls(RadarControls {
            tilt_deg,
            range_nm,
            gain_db,
            ..RadarControls::default()
        });
        let position = |flown_m: f64| {
            Geodetic::from_degrees(
                26.12 + (north_m + flown_m) / 111_320.0,
                -75.82 + east_m / (111_320.0 * 26.12_f64.to_radians().cos()),
                HEIGHT_M,
            )
        };
        let started = std::time::Instant::now();
        let mut painted = 0u32;
        for second in 0..=30u32 {
            let ticks = u128::from(second) * u128::from(TICKS_PER_SECOND);
            let platform = RadarPlatform {
                at: SimInstant::from_ticks_u128(ticks),
                position: position(GROUND_SPEED_M_S * f64::from(second)),
                velocity_ned_m_s: DVec3::new(GROUND_SPEED_M_S, 0.0, 0.0),
                heading_rad: 0.0,
                pitch_rad: 0.0,
                roll_rad: 0.0,
            };
            let scene = RfScene {
                air: &air,
                surface: &OpenSea,
                emitters: &[],
                utc: utc.advanced_by(f64::from(second)),
            };
            painted = painted.wrapping_add(radar.advance(&platform, scene)?);
        }
        let swept = started.elapsed();
        let side = screen.size_px();
        let started = std::time::Instant::now();
        let picture = screen.draw(&radar, ScopeUp::North);
        let drawn = started.elapsed();
        let path = folder.join(format!("{name}.png"));
        image::save_buffer(&path, picture, side, side, image::ExtendedColorType::Rgba8).map_err(
            |source| ScopeError::Write {
                path: path.clone(),
                source,
            },
        )?;
        tracing::info!(name, painted, ?swept, ?drawn, "scope drawn");
    }
    Ok(())
}
