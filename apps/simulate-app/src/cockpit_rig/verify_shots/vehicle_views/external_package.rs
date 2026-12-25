//! An aircraft package from outside the build, drawn as the application draws it: its
//! declared views cold, idling and in flight, and its gear down, half way and up.

use std::path::{Path, PathBuf};

use glam::DVec3;
use sim_core::ControlInputs;
use sim_render::{Camera, CameraPose};
use sim_scenario::{OperatorViewportMode, SimTimeScale};
use sim_scenery::AerodromeId;

use super::super::VerifyHarness;
use super::{draw_camera, render_declared_views, spawn_and_settle, wanted};
use crate::error::AppSimError;
use crate::esc_menu::SpawnMode;
use crate::vehicles::FreeFlightVehicle;

/// Extra close-ups, `name:ex,ey,ez:tx,ty,tz:fov` parted by `;`: eye and target in metres
/// right, forward and up of the model origin, and the vertical field of view in degrees.
const SHOTS_ENV: &str = "SIMULATE_VIEW_SHOTS";
/// Control steps in which the gear must reach a position.
const GEAR_STEPS: u32 = 400;

/// A camera fixed to the airframe, in model axes.
#[derive(Clone)]
struct ModelShot {
    name: String,
    eye: DVec3,
    target: DVec3,
    fov_y_deg: f64,
}

impl ModelShot {
    fn camera(&self, h: &VerifyHarness) -> Camera {
        let state = h.flight.display_vehicle_state();
        let to_ecef = |v: DVec3| state.attitude * DVec3::new(v.y, v.x, -v.z);
        let origin = state.position_ecef + state.attitude * h.flight.model_origin_from_cg_frd_m();
        Camera {
            pose: CameraPose::looking(
                origin + to_ecef(self.eye),
                to_ecef(self.target - self.eye),
                to_ecef(DVec3::Z),
            ),
            fov_y_rad: self.fov_y_deg.to_radians(),
            near_m: 0.05,
        }
    }
}

fn numbers(text: &str) -> Option<DVec3> {
    let parsed: Vec<f64> = text
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    <[f64; 3]>::try_from(parsed).ok().map(DVec3::from)
}

/// The close-ups asked for in [`SHOTS_ENV`]; a malformed one is an error, not a gap.
fn requested_shots() -> Result<Vec<ModelShot>, AppSimError> {
    let text = std::env::var(SHOTS_ENV).unwrap_or_default();
    text.split(';')
        .filter(|one| !one.trim().is_empty())
        .map(|one| {
            let parts: Vec<&str> = one.trim().split(':').collect();
            let shot = match parts.as_slice() {
                [name, eye, target, fov] => numbers(eye)
                    .zip(numbers(target))
                    .zip(fov.parse().ok())
                    .map(|((eye, target), fov_y_deg)| ModelShot {
                        name: (*name).to_owned(),
                        eye,
                        target,
                        fov_y_deg,
                    }),
                _ => None,
            };
            shot.ok_or_else(|| AppSimError::Screenshot {
                detail: format!("{SHOTS_ENV}: cannot read {one:?}"),
            })
        })
        .collect()
}

/// Two views of the whole gear, from distances that fit an airframe of `radius_m`.
fn gear_shots(radius_m: f64) -> Vec<ModelShot> {
    [
        ("front_low", DVec3::new(-0.9, 1.6, -0.45)),
        ("below", DVec3::new(-0.35, 0.35, -1.7)),
    ]
    .into_iter()
    .map(|(name, eye)| ModelShot {
        name: name.to_owned(),
        eye: eye * radius_m,
        target: DVec3::ZERO,
        fov_y_deg: 34.0,
    })
    .collect()
}

fn draw(h: &mut VerifyHarness, s: &ModelShot, dir: &Path, tag: &str) -> Result<(), AppSimError> {
    let name = format!("{tag}_{}", s.name);
    if !wanted(&name) {
        return Ok(());
    }
    draw_camera(h, |h| Some(s.camera(h)), &dir.join(format!("{name}.png")))
}

/// Flies on until the gear is within a step of `position`.
fn move_gear(h: &mut VerifyHarness, down: bool, position: f64) -> Result<(), AppSimError> {
    h.flight.update_system_controls(|sys| sys.gear_down = down);
    // Doors may still be shutting over the last hundredths, so an end stop has to be reached.
    let near = if (0.01..0.99).contains(&position) {
        0.02
    } else {
        1e-4
    };
    for _ in 0..GEAR_STEPS {
        if (h.flight.display_articulation().gear_pos_norm - position).abs() < near {
            return Ok(());
        }
        h.flight.advance_by(
            0.05,
            ControlInputs {
                throttle: 0.8,
                ..ControlInputs::default()
            },
            SimTimeScale::RealTime,
        )?;
    }
    Err(AppSimError::Screenshot {
        detail: format!("the gear never reached {position}"),
    })
}

/// Every view of the package cold on its stand, idling on the runway, and in flight gear up.
fn draw_phases(
    h: &mut VerifyHarness,
    dir: &Path,
    id: &str,
    closeups: &[ModelShot],
) -> Result<(), AppSimError> {
    for (spawn, phase) in [
        (SpawnMode::Ramp, "cold"),
        (SpawnMode::Threshold, "parked"),
        (SpawnMode::Overhead, "flying"),
    ] {
        match spawn {
            SpawnMode::Ramp => stand_cold(h)?,
            _ => spawn_and_settle(h, spawn)?,
        }
        if spawn == SpawnMode::Overhead {
            move_gear(h, false, 0.0)?;
        }
        render_declared_views(h, dir, &format!("{id}_{phase}"))?;
        h.rig
            .supervisor_mut()
            .set_viewport_mode(OperatorViewportMode::Chase);
        for s in closeups {
            draw(h, s, dir, &format!("{id}_{phase}"))?;
        }
    }
    Ok(())
}

/// Parks the aircraft on a stand with its engines stopped.
fn stand_cold(h: &mut VerifyHarness) -> Result<(), AppSimError> {
    if let Some(diagram) = h.rig.supervisor().diagram(AerodromeId::NewarkKewr).cloned() {
        h.flight.spawn_at_aerodrome(&diagram, 0, SpawnMode::Ramp)?;
    }
    for _ in 0..30 {
        h.flight
            .advance_by(0.05, ControlInputs::default(), SimTimeScale::RealTime)?;
    }
    Ok(())
}

#[test]
#[ignore = "draws the packages in $SIMULATE_IMPORT_VARIANT into $SIMULATE_VERIFY_OUT"]
fn render_external_package_views() -> Result<(), AppSimError> {
    let Some(dir) = std::env::var_os("SIMULATE_VERIFY_OUT").map(PathBuf::from) else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir).map_err(|e| AppSimError::Screenshot {
        detail: e.to_string(),
    })?;
    let Some(mut h) = VerifyHarness::new()? else {
        return Ok(());
    };
    h.rig.set_show_instruments(false);
    h.rig.set_show_conformal_hud(false);
    h.rig
        .supervisor_mut()
        .set_free_aerodrome(AerodromeId::NewarkKewr);
    let packages: Vec<(u16, String)> = (h.flight.liveries().externals().iter())
        .map(|meta| (meta.slot, meta.aircraft_id.clone()))
        .collect();
    assert!(!packages.is_empty(), "no external package was imported");
    let closeups = requested_shots()?;
    for (slot, id) in packages {
        let radius_m = (h.flight.liveries_mut().usd_asset_for(&id, None)?)
            .map_or(12.0, |asset| f64::from(asset.bounding_radius_m()));
        h.flight.select_vehicle(FreeFlightVehicle::External(slot))?;
        draw_phases(&mut h, &dir, &id, &closeups)?;
        for (down, position, phase) in [
            (true, 1.0, "gear_down"),
            (false, 0.5, "gear_transit"),
            (false, 0.0, "gear_up"),
        ] {
            move_gear(&mut h, down, position)?;
            for s in &gear_shots(radius_m) {
                draw(&mut h, s, &dir, &format!("{id}_{phase}"))?;
            }
        }
    }
    h.gpu.check_device()?;
    Ok(())
}
