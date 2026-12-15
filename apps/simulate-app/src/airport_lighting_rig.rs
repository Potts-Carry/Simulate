//! Cockpit COM1 frequency / Pilot-Controlled Lighting (PCL) and ATC tower
//! runway lighting state wrapper for `simulate-app`.

use sim_core::SimInstant;
use sim_geo::{Geodetic, LocalFrame};
use sim_scenery::{
    AirportLightingController, AirportRecord, LandingRunwayGeometry, LightingEnvironment,
    PclKeyOutcome, RunwayLightGroupLevels, TowerLightingOverride,
};

use crate::esc_menu::view::AirportLightingUiStatus;
use crate::sky_rig::SkyFrame;

/// Default UNICOM / CTAF fallback frequency in kHz (`122.800 MHz`).
pub const DEFAULT_COM1_KHZ: u32 = 122_800;

/// Owns cockpit COM1 active frequency, FAA AIM 2-1-8 PCL receiver state,
/// and ATC tower 5-step manual override for the active airport.
#[derive(Debug, Clone)]
pub struct AirportLightingRig {
    controller: AirportLightingController,
    com1_khz: u32,
    synced_airport: String,
    last_groups: RunwayLightGroupLevels,
}

impl Default for AirportLightingRig {
    fn default() -> Self {
        Self::new()
    }
}

impl AirportLightingRig {
    /// Creates an automatic lighting rig tuned to `122.800 MHz`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            controller: AirportLightingController::default(),
            com1_khz: DEFAULT_COM1_KHZ,
            synced_airport: String::new(),
            last_groups: RunwayLightGroupLevels::OFF,
        }
    }

    /// Currently tuned cockpit COM1 frequency, kHz (e.g. `122_800` for `122.800 MHz`).
    #[must_use]
    pub const fn com1_khz(&self) -> u32 {
        self.com1_khz
    }

    /// Manually tunes cockpit COM1 to `freq_khz` (clamped to VHF aviation band `118_000..=136_975`).
    #[cfg(test)]
    pub fn set_com1_khz(&mut self, freq_khz: u32) {
        self.com1_khz = freq_khz.clamp(118_000, 136_975);
    }

    /// Synchronizes COM1 and resets stale PCL activations whenever the active airport changes.
    pub fn sync_airport(&mut self, record: Option<&AirportRecord>) {
        let code = record.map_or("", |r| r.ids.primary.as_str());
        if self.synced_airport == code {
            return;
        }
        self.synced_airport.clear();
        self.synced_airport.push_str(code);
        self.controller.pcl.reset();
        self.tune_com1_to_airport_pcl(record);
    }

    /// Tunes COM1 to the airport's published PCL trigger frequency (or CTAF / Tower / UNICOM fallback).
    pub fn tune_com1_to_airport_pcl(&mut self, record: Option<&AirportRecord>) -> u32 {
        let target = record
            .and_then(effective_pcl_khz)
            .or_else(|| record.and_then(primary_com_khz))
            .unwrap_or(DEFAULT_COM1_KHZ);
        self.com1_khz = target;
        target
    }

    /// Keys COM1 PTT once at simulation instant `now` against `record`'s PCL trigger frequency.
    pub fn key_ptt(&mut self, now: SimInstant, record: Option<&AirportRecord>) -> PclKeyOutcome {
        self.sync_airport(record);
        let pcl_khz = record.and_then(effective_pcl_khz);
        self.controller.pcl.key_mic(now, self.com1_khz, pcl_khz)
    }

    /// Sets the ATC tower / instructor lighting mode directly.
    #[cfg(test)]
    pub fn set_tower_override(&mut self, mode: TowerLightingOverride) {
        self.controller.tower_override = mode;
    }

    /// Cycles the tower lighting override forwards (`Auto -> Off -> Step 1..5 -> Auto`) or backwards.
    pub fn step_tower_override(&mut self, forward: bool) -> TowerLightingOverride {
        let next = if forward {
            self.controller.tower_override.cycle_next()
        } else {
            self.controller.tower_override.cycle_prev()
        };
        self.controller.tower_override = next;
        next
    }

    /// Evaluates per-group runway light levels at `now` under `sky` for `runway`.
    pub fn evaluate(
        &mut self,
        now: SimInstant,
        record: Option<&AirportRecord>,
        runway: Option<&LandingRunwayGeometry>,
        sky: &SkyFrame<'_>,
    ) -> RunwayLightGroupLevels {
        self.sync_airport(record);
        self.controller.pcl.tick(now);
        let Some(rwy) = runway else {
            self.last_groups = RunwayLightGroupLevels::OFF;
            return RunwayLightGroupLevels::OFF;
        };
        let env = lighting_environment_for_runway(rwy, sky);
        let levels = self.controller.evaluate(now, rwy, &env);
        self.last_groups = levels;
        levels
    }

    /// Formats the Flight Hub / instructor lighting status readout at `now`.
    #[must_use]
    pub fn ui_status(
        &self,
        now: SimInstant,
        record: Option<&AirportRecord>,
    ) -> AirportLightingUiStatus {
        let pcl_target = record.and_then(effective_pcl_khz);
        let pcl_state = if let Some(level) = self.controller.pcl.active_level(now) {
            let rem_min = (self.controller.pcl.remaining_s(now) / 60.0).ceil() as u32;
            format!("PCL {} {}M", level.label(), rem_min.max(1))
        } else if let Some(khz) = pcl_target {
            let clicks = self.controller.pcl.pending_clicks(now);
            if clicks > 0 {
                format!("PCL {clicks} CLICKS")
            } else {
                format!("PCL {}", format_mhz(khz))
            }
        } else {
            "NO PCL".to_owned()
        };
        AirportLightingUiStatus {
            tower_label: self.controller.tower_override.label().to_owned(),
            com1_mhz: format_mhz(self.com1_khz),
            pcl_state,
            summary: summarize_groups(self.last_groups),
        }
    }
}

/// Resolves an airport's effective PCL trigger frequency in kHz, if any.
#[must_use]
pub fn effective_pcl_khz(record: &AirportRecord) -> Option<u32> {
    record.lighting.pcl_freq_khz
}

fn primary_com_khz(record: &AirportRecord) -> Option<u32> {
    use flightbag::FrequencyRole;
    [
        FrequencyRole::Ctaf,
        FrequencyRole::Tower,
        FrequencyRole::Unicom,
    ]
    .into_iter()
    .find_map(|role| {
        record
            .frequencies
            .iter()
            .find(|f| f.role == role)
            .map(|f| f.khz)
    })
}

/// Computes local solar elevation, visibility, and BKN/OVC ceiling AGL at `rwy`.
#[must_use]
pub fn lighting_environment_for_runway(
    rwy: &LandingRunwayGeometry,
    sky: &SkyFrame<'_>,
) -> LightingEnvironment {
    let thr = Geodetic::from_degrees(
        rwy.threshold.latitude_deg,
        rwy.threshold.longitude_deg,
        rwy.threshold.ellipsoidal_height_m,
    );
    let local = LocalFrame::at(&thr);
    let sun_dir = sky.environment.sun.direction_fixed.normalize_or_zero();
    let sun_elevation_deg = sun_dir.dot(local.up()).clamp(-1.0, 1.0).asin().to_degrees();
    let vis_m = sky.atmosphere.visibility_m.max(50.0);
    let ceiling_agl_m = if sky.atmosphere.cloud_cover >= 0.55 {
        Some((f64::from(sky.atmosphere.cloud_base_m) - rwy.field_elevation_msl_m).max(0.0) as f32)
    } else {
        None
    };
    LightingEnvironment {
        sun_elevation_deg,
        visibility_m: vis_m,
        ceiling_agl_m,
        in_cloud_fraction: 0.0,
    }
}

fn format_mhz(khz: u32) -> String {
    format!("{}.{:03}", khz / 1_000, khz % 1_000)
}

fn summarize_groups(g: RunwayLightGroupLevels) -> String {
    let mut parts: Vec<&'static str> = Vec::new();
    if g.edge > 0.0 {
        parts.push("EDGE");
    }
    if g.approach_steady > 0.0 || g.approach_flasher > 0.0 {
        parts.push("ALS");
    }
    if g.reil > 0.0 || g.reciprocal_reil > 0.0 {
        parts.push("REIL");
    }
    if g.centerline > 0.0 {
        parts.push("RCLL");
    }
    if g.tdz > 0.0 {
        parts.push("TDZ");
    }
    if g.vgsi > 0.0 || g.reciprocal_vgsi > 0.0 {
        parts.push("VGSI");
    }
    if parts.is_empty() {
        "ACTIVE NONE".to_owned()
    } else {
        format!("ACTIVE {}", parts.join(" "))
    }
}

impl crate::cockpit_rig::CockpitRig {
    /// Borrows the cockpit's COM1 / PCL and tower lighting controller.
    #[must_use]
    pub const fn airport_lighting(&self) -> &AirportLightingRig {
        &self.airport_lighting
    }

    /// Keys cockpit COM1 PTT once at `now` for FAA AIM 2-1-8 Pilot-Controlled Lighting.
    pub fn key_com1_ptt(
        &mut self,
        now: SimInstant,
        profile: Option<sim_scenario::ScenarioProfile>,
    ) -> PclKeyOutcome {
        let record = self.supervisor().active_airport_record(profile).cloned();
        self.airport_lighting.key_ptt(now, record.as_ref())
    }

    /// Tunes cockpit COM1 to the active airport's published PCL / CTAF frequency.
    pub fn tune_com1_pcl(&mut self, profile: Option<sim_scenario::ScenarioProfile>) -> u32 {
        let record = self.supervisor().active_airport_record(profile).cloned();
        self.airport_lighting
            .tune_com1_to_airport_pcl(record.as_ref())
    }

    /// Steps the ATC tower / instructor runway lighting override (`Auto`/`Off`/`Step 1..=5`).
    pub fn step_tower_lighting(&mut self, forward: bool) -> TowerLightingOverride {
        self.airport_lighting.step_tower_override(forward)
    }

    /// Formats the active airport lighting and PCL status readout for the Flight Hub.
    #[must_use]
    pub fn airport_lighting_ui_status(
        &self,
        now: SimInstant,
        profile: Option<sim_scenario::ScenarioProfile>,
    ) -> AirportLightingUiStatus {
        let record = self.supervisor().active_airport_record(profile);
        self.airport_lighting.ui_status(now, record)
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use sim_core::{SimInstant, TickSpan};
    use sim_geo::BodyEllipsoid;
    use sim_scenery::{
        CatalogVerticalDatum, PclKeyOutcome, PclLevel, TowerLightingOverride,
        builtin_airport_database,
    };

    use super::*;

    fn at_secs(secs: u64) -> SimInstant {
        SimInstant::START.advanced(TickSpan::from_seconds_and_subsec_ticks(secs, 0))
    }

    #[test]
    fn smq_auto_tunes_custom_pcl_frequency_and_keys_3_5_7_clicks() {
        let db = builtin_airport_database();
        let (_, smq) = db.by_code("SMQ").expect("SMQ in database");
        let rwy30 = smq
            .landing_runway("30", CatalogVerticalDatum::OrthometricMslEgm96.into())
            .expect("SMQ 30");
        let mut rig = AirportLightingRig::new();
        rig.sync_airport(Some(smq));
        assert_eq!(rig.com1_khz(), 118_325);

        // Wrong frequency is ignored
        rig.set_com1_khz(122_800);
        assert_eq!(
            rig.key_ptt(at_secs(10), Some(smq)),
            PclKeyOutcome::IgnoredWrongFrequency
        );

        // Re-tune to SMQ PCL (118.325) and click 5 times -> Medium
        assert_eq!(rig.tune_com1_to_airport_pcl(Some(smq)), 118_325);
        for i in 0..5 {
            let outcome = rig.key_ptt(at_secs(20 + i), Some(smq));
            if i == 4 {
                assert_eq!(
                    outcome,
                    PclKeyOutcome::Activated {
                        level: PclLevel::Medium,
                        clicks: 5
                    }
                );
            }
        }
        // Noon clear sky: PCL lights up edge/REIL/PAPI on SMQ
        let thr = Geodetic::from_degrees(
            rwy30.threshold.latitude_deg,
            rwy30.threshold.longitude_deg,
            rwy30.threshold.ellipsoidal_height_m,
        );
        let sun_up = LocalFrame::at(&thr).up();
        let sky = SkyFrame::fixed_sun(BodyEllipsoid::WGS84, sun_up);
        let active = rig.evaluate(at_secs(30), Some(smq), Some(&rwy30), &sky);
        assert!(active.edge > 0.5);
        assert!(active.reil > 0.5);
        assert!(active.vgsi > 0.5);
        // After 15 min expiry, clear daytime VFR turns SMQ lights back off
        let expired = rig.evaluate(at_secs(24 + 901), Some(smq), Some(&rwy30), &sky);
        assert_eq!(expired.edge, 0.0);
        assert_eq!(expired.reil, 0.0);
    }

    #[test]
    fn tower_override_cycles_and_overrides_clear_daytime_vfr_at_kdov() {
        let db = builtin_airport_database();
        let (_, kdov) = db.by_code("KDOV").expect("KDOV in database");
        let rwy01 = kdov
            .landing_runway("01", CatalogVerticalDatum::OrthometricMslEgm96.into())
            .expect("KDOV 01");
        let thr = Geodetic::from_degrees(
            rwy01.threshold.latitude_deg,
            rwy01.threshold.longitude_deg,
            rwy01.threshold.ellipsoidal_height_m,
        );
        let sky = SkyFrame::fixed_sun(BodyEllipsoid::WGS84, LocalFrame::at(&thr).up());
        let mut rig = AirportLightingRig::new();
        let auto_day = rig.evaluate(at_secs(5), Some(kdov), Some(&rwy01), &sky);
        assert_eq!(auto_day.edge, 0.0);
        assert_eq!(auto_day.centerline, 0.0);
        assert_eq!(auto_day.tdz, 0.0);
        assert_eq!(auto_day.approach_steady, 0.0);

        rig.set_tower_override(TowerLightingOverride::Step(5));
        let forced = rig.evaluate(at_secs(6), Some(kdov), Some(&rwy01), &sky);
        assert_eq!(forced.edge, 1.0);
        assert_eq!(forced.centerline, 1.0);
        assert_eq!(forced.tdz, 1.0);
        assert_eq!(forced.approach_steady, 1.0);
        assert_eq!(forced.approach_flasher, 1.0);

        // Verify sun below horizon (night) turns lights on automatically
        rig.set_tower_override(TowerLightingOverride::Auto);
        let night_sky = SkyFrame::fixed_sun(BodyEllipsoid::WGS84, -LocalFrame::at(&thr).up());
        let auto_night = rig.evaluate(at_secs(7), Some(kdov), Some(&rwy01), &night_sky);
        assert!(auto_night.edge > 0.0);
        assert!(auto_night.centerline > 0.0);
        let _ = DVec3::ZERO;
    }
}
