use sim_scenario::{OperatorViewportMode, PatternLeg, ScenarioProfile};
use sim_scenery::AerodromeId;

pub(super) enum StageTarget {
    Pattern {
        profile: ScenarioProfile,
        leg: PatternLeg,
        extra_s: f64,
    },
    FreeAirport {
        aerodrome: AerodromeId,
        advance_s: f64,
    },
}

pub(super) struct GalleryShot {
    pub(super) filename: &'static str,
    pub(super) caption: &'static str,
    pub(super) stage: StageTarget,
    pub(super) viewport: OperatorViewportMode,
    pub(super) virtual_camera_index: usize,
    pub(super) show_instruments: bool,
    pub(super) show_hud: bool,
}

pub(super) fn gallery_shots() -> Vec<GalleryShot> {
    let mut shots = gallery_shots_47n();
    shots.extend(gallery_shots_kewr_and_kdov());
    shots
}

fn gallery_shots_47n() -> Vec<GalleryShot> {
    vec![
        GalleryShot {
            filename: "01_47n_upwind_cockpit.png",
            caption: "47N Rwy 07 — Upwind Climbout (Cockpit + Conformal HUD + SVS/Chart/HSI)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::Airport47NUncontrolledPattern,
                leg: PatternLeg::Upwind,
                extra_s: 1.0,
            },
            viewport: OperatorViewportMode::Cockpit,
            virtual_camera_index: 0,
            show_instruments: true,
            show_hud: true,
        },
        GalleryShot {
            filename: "02_47n_downwind_left_window.png",
            caption: "47N Rwy 07 — Midfield Left Downwind (Left Pattern Window Cam)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::Airport47NUncontrolledPattern,
                leg: PatternLeg::Downwind,
                extra_s: 7.5,
            },
            viewport: OperatorViewportMode::SensorAperture,
            virtual_camera_index: 2,
            show_instruments: true,
            show_hud: false,
        },
        GalleryShot {
            filename: "03_47n_short_final_cockpit.png",
            caption: "47N Rwy 07 — Stabilized 3 deg Short Final, Flaps 30 (Cockpit + HUD)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::Airport47NUncontrolledPattern,
                leg: PatternLeg::Final,
                extra_s: 26.0,
            },
            viewport: OperatorViewportMode::Cockpit,
            virtual_camera_index: 0,
            show_instruments: true,
            show_hud: true,
        },
        GalleryShot {
            filename: "03b_47n_surface_diagram_chart.png",
            caption: "47N Central Jersey (CTAF) — Full 2D OSM Airport Surface Diagram (ChartMap)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::Airport47NUncontrolledPattern,
                leg: PatternLeg::Upwind,
                extra_s: 1.0,
            },
            viewport: OperatorViewportMode::ChartMap,
            virtual_camera_index: 0,
            show_instruments: false,
            show_hud: false,
        },
    ]
}

fn gallery_shots_kewr_and_kdov() -> Vec<GalleryShot> {
    vec![
        GalleryShot {
            filename: "04_kewr_surface_diagram_chart.png",
            caption: "KEWR Newark Class B — Full 2D OSM Airport Surface Diagram (ChartMap)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::AirportKewrToweredPattern,
                leg: PatternLeg::Upwind,
                extra_s: 2.0,
            },
            viewport: OperatorViewportMode::ChartMap,
            virtual_camera_index: 0,
            show_instruments: false,
            show_hud: false,
        },
        GalleryShot {
            filename: "05_kewr_final_tower_ptz.png",
            caption: "KEWR Rwy 22L — Short Final from Newark Control Tower (Tower PTZ Auto-Track)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::AirportKewrToweredPattern,
                leg: PatternLeg::Final,
                extra_s: 29.5,
            },
            viewport: OperatorViewportMode::SensorAperture,
            virtual_camera_index: 3,
            show_instruments: true,
            show_hud: false,
        },
        GalleryShot {
            filename: "06_kewr_base_to_final_chase.png",
            caption: "KEWR Rwy 22L — Base-to-Final Turn (External Chase + 6-DoF Airframe + Dock)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::AirportKewrToweredPattern,
                leg: PatternLeg::Final,
                extra_s: 3.0,
            },
            viewport: OperatorViewportMode::Chase,
            virtual_camera_index: 0,
            show_instruments: true,
            show_hud: false,
        },
        GalleryShot {
            filename: "07_kewr_short_final_cockpit.png",
            caption: "KEWR Rwy 22L — Stabilized Short Final, Flaps 30 (Cockpit + HUD + Dock)",
            stage: StageTarget::Pattern {
                profile: ScenarioProfile::AirportKewrToweredPattern,
                leg: PatternLeg::Final,
                extra_s: 25.0,
            },
            viewport: OperatorViewportMode::Cockpit,
            virtual_camera_index: 0,
            show_instruments: true,
            show_hud: true,
        },
        GalleryShot {
            filename: "08_kdov_overhead_belly_nadir.png",
            caption: "KDOV Dover — Overhead Runway Crossing (Belly Nadir Optical Sensor + Dock)",
            stage: StageTarget::FreeAirport {
                aerodrome: AerodromeId::DoverKdov,
                advance_s: 12.0,
            },
            viewport: OperatorViewportMode::SensorAperture,
            virtual_camera_index: 1,
            show_instruments: true,
            show_hud: false,
        },
    ]
}
