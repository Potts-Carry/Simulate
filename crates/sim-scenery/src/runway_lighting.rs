//! Deterministic airfield runway lighting controller: solar/weather VFR/IMC
//! gating, FAA AIM 2-1-8 Pilot-Controlled Lighting (PCL), and ATC tower 5-step
//! intensity selection per installed lighting group.

mod pcl;
#[cfg(test)]
mod tests;

use flightbag::{AirportLightingPolicy, LandingRunwayGeometry, LightGroupMask, LightingSchedule};
use sim_spacetime::SimInstant;

pub use pcl::{PCL_ACTIVE_DURATION_S, PCL_CLICK_WINDOW_S, PclController, PclKeyOutcome, PclLevel};

/// VFR minimum horizontal visibility threshold, metres (~3 SM).
pub const VFR_VISIBILITY_MIN_M: f32 = 5_000.0;
/// VFR minimum cloud ceiling threshold AGL, metres (1,000 ft).
pub const VFR_CEILING_MIN_AGL_M: f32 = 304.8;

/// Discrete 5-step runway lighting intensity setting (FAA Order JO 7110.65).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum LightingStep {
    /// Lights extinguished (`0.0`).
    #[default]
    Off = 0,
    /// Step 1 — Lowest night setting (~1–3% candela).
    Step1 = 1,
    /// Step 2 — Low night setting (~10% candela).
    Step2 = 2,
    /// Step 3 — Medium / standard twilight or night setting (~25–30% candela).
    Step3 = 3,
    /// Step 4 — High / IMC approach setting (~60% candela).
    Step4 = 4,
    /// Step 5 — Maximum / severe IMC or daytime high setting (100% candela).
    Step5 = 5,
}

impl LightingStep {
    /// Perceptual luminous output multiplier in `0.0..=1.0` (`0.0` strictly when `Off`).
    #[must_use]
    pub const fn luminance(self) -> f32 {
        match self {
            Self::Off => 0.0,
            Self::Step1 => 0.22,
            Self::Step2 => 0.40,
            Self::Step3 => 0.62,
            Self::Step4 => 0.82,
            Self::Step5 => 1.00,
        }
    }

    /// Converts a step index `0..=5` into a [`LightingStep`], clamping above 5.
    #[must_use]
    pub const fn from_u8(step: u8) -> Self {
        match step {
            0 => Self::Off,
            1 => Self::Step1,
            2 => Self::Step2,
            3 => Self::Step3,
            4 => Self::Step4,
            _ => Self::Step5,
        }
    }
}

/// ATC tower / instructor runway lighting control mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TowerLightingOverride {
    /// Automatic day/twilight/night, VFR/IMC, airport schedule, and PCL gating.
    #[default]
    Auto,
    /// Force all runway lighting groups off (`0.0`).
    Off,
    /// Manual tower step (`1..=5`), overriding automatic day/night gating.
    Step(u8),
}

impl TowerLightingOverride {
    /// Cycles `Auto -> Off -> Step(1) -> ... -> Step(5) -> Auto`.
    #[must_use]
    pub const fn cycle_next(self) -> Self {
        match self {
            Self::Auto => Self::Off,
            Self::Off => Self::Step(1),
            Self::Step(s) if s < 5 => Self::Step(s + 1),
            Self::Step(_) => Self::Auto,
        }
    }

    /// Cycles backwards `Auto -> Step(5) -> ... -> Step(1) -> Off -> Auto`.
    #[must_use]
    pub const fn cycle_prev(self) -> Self {
        match self {
            Self::Auto => Self::Step(5),
            Self::Step(s) if s > 1 => Self::Step(s - 1),
            Self::Step(_) => Self::Off,
            Self::Off => Self::Auto,
        }
    }

    /// Short uppercase label safe for cockpit and Flight Hub glyph packs.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::Off => "OFF",
            Self::Step(1) => "STEP 1",
            Self::Step(2) => "STEP 2",
            Self::Step(3) => "STEP 3",
            Self::Step(4) => "STEP 4",
            Self::Step(_) => "STEP 5",
        }
    }
}

/// Local solar and weather conditions used to gate automatic runway lighting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightingEnvironment {
    /// Geometric solar elevation angle above the local horizon, degrees.
    pub sun_elevation_deg: f64,
    /// Horizontal meteorological visibility, metres.
    pub visibility_m: f32,
    /// Lowest broken/overcast (`coverage >= 0.55`) cloud ceiling height AGL, metres.
    pub ceiling_agl_m: Option<f32>,
    /// Fraction by which the observer/field is immersed in cloud/fog (`0..=1`).
    pub in_cloud_fraction: f32,
}

impl LightingEnvironment {
    /// Returns `true` when conditions are IMC or low visibility (`vis < 5 km`,
    /// ceiling `< 1,000 ft AGL`, or cloud immersion `> 10%`).
    #[must_use]
    pub fn is_imc(&self) -> bool {
        self.visibility_m < VFR_VISIBILITY_MIN_M
            || self
                .ceiling_agl_m
                .is_some_and(|ceil| ceil < VFR_CEILING_MIN_AGL_M)
            || self.in_cloud_fraction > 0.10
    }

    /// Returns `true` in clear daytime VFR (sun above horizon and VFR weather).
    #[must_use]
    pub fn is_day_vfr(&self) -> bool {
        self.sun_elevation_deg > 0.0 && !self.is_imc()
    }
}

/// Independently controlled luminous intensities (`0.0..=1.0`, `0.0` = strictly off)
/// for every lighting group on the active runway.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RunwayLightGroupLevels {
    /// Runway edge (`HIRL`/`MIRL`/`LIRL`), threshold, and far-end bars.
    pub edge: f32,
    /// Runway Centerline Lights (`RCLL`).
    pub centerline: f32,
    /// Touchdown Zone Lights (`TDZL`).
    pub tdz: f32,
    /// Approach lighting steady lamps (`ALSF`/`MALSR`/`MALS`/`SALS`/etc.).
    pub approach_steady: f32,
    /// Approach lighting sequenced flashers ("rabbit" / RAIL / ODALS).
    pub approach_flasher: f32,
    /// Primary-end Runway End Identifier Lights (`REIL`).
    pub reil: f32,
    /// Primary-end Visual Glideslope Indicator (`PAPI`/`APAPI`/`VASI`/etc.).
    pub vgsi: f32,
    /// Reciprocal-end Visual Glideslope Indicator.
    pub reciprocal_vgsi: f32,
    /// Reciprocal-end Runway End Identifier Lights (`REIL`).
    pub reciprocal_reil: f32,
}

impl RunwayLightGroupLevels {
    /// Every runway light group strictly extinguished (`0.0`).
    pub const OFF: Self = Self {
        edge: 0.0,
        centerline: 0.0,
        tdz: 0.0,
        approach_steady: 0.0,
        approach_flasher: 0.0,
        reil: 0.0,
        vgsi: 0.0,
        reciprocal_vgsi: 0.0,
        reciprocal_reil: 0.0,
    };

    /// Returns `true` when at least one light group has non-zero intensity.
    #[must_use]
    pub fn is_any_active(&self) -> bool {
        self.edge > 0.0
            || self.centerline > 0.0
            || self.tdz > 0.0
            || self.approach_steady > 0.0
            || self.approach_flasher > 0.0
            || self.reil > 0.0
            || self.vgsi > 0.0
            || self.reciprocal_vgsi > 0.0
            || self.reciprocal_reil > 0.0
    }

    /// Peak surface/approach light intensity (used for night fog ambient sky bounce).
    #[must_use]
    pub fn max_surface_intensity(&self) -> f32 {
        self.edge
            .max(self.centerline)
            .max(self.tdz)
            .max(self.approach_steady)
            .max(self.reil)
    }
}

/// Stateful controller combining FAA AIM 2-1-8 PCL and ATC tower 5-step overrides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AirportLightingController {
    /// Deterministic `SimInstant`-driven Pilot-Controlled Lighting receiver.
    pub pcl: PclController,
    /// Tower / instructor manual intensity override (`Auto` by default).
    pub tower_override: TowerLightingOverride,
}

impl AirportLightingController {
    /// Evaluates exact per-group luminous intensities for `rwy` at `now` under `env`.
    #[must_use]
    pub fn evaluate(
        &self,
        now: SimInstant,
        rwy: &LandingRunwayGeometry,
        env: &LightingEnvironment,
    ) -> RunwayLightGroupLevels {
        match self.tower_override {
            TowerLightingOverride::Off => RunwayLightGroupLevels::OFF,
            TowerLightingOverride::Step(step) => {
                let lum = LightingStep::from_u8(step.clamp(1, 5)).luminance();
                gate_installed(
                    rwy,
                    RunwayLightGroupLevels {
                        edge: lum,
                        centerline: lum,
                        tdz: lum,
                        approach_steady: lum,
                        approach_flasher: if step >= 3 { lum } else { 0.0 },
                        reil: lum,
                        vgsi: lum,
                        reciprocal_vgsi: lum,
                        reciprocal_reil: lum,
                    },
                )
            }
            TowerLightingOverride::Auto => self.evaluate_auto(now, rwy, env),
        }
    }

    fn evaluate_auto(
        &self,
        now: SimInstant,
        rwy: &LandingRunwayGeometry,
        env: &LightingEnvironment,
    ) -> RunwayLightGroupLevels {
        let policy = rwy.lighting_policy;
        let pcl = self.pcl.active_level(now);
        let dark = env.sun_elevation_deg <= 0.0;
        let imc = env.is_imc();
        let mut out = RunwayLightGroupLevels::OFF;

        if rwy.towered {
            apply_tower_auto(rwy, env, dark, imc, &mut out);
        } else {
            apply_untowered_auto(policy, dark, imc, &mut out);
        }
        if let Some(level) = pcl {
            apply_pcl_level(policy, level, &mut out);
        }
        apply_continuous_groups(rwy, policy, dark, &mut out);
        gate_installed(rwy, out)
    }
}

fn apply_tower_auto(
    rwy: &LandingRunwayGeometry,
    env: &LightingEnvironment,
    dark: bool,
    imc: bool,
    out: &mut RunwayLightGroupLevels,
) {
    // Towered VGSI operates continuously at high daytime candela, stepped smoothly at night.
    let vgsi_lum = if dark && !imc { 0.72 } else { 1.0 };
    out.vgsi = vgsi_lum;
    out.reciprocal_vgsi = vgsi_lum;

    if !dark && !imc {
        // Clear daytime VFR: surface/approach/REIL remain strictly off (0.0).
        return;
    }
    let step = auto_tower_step(env, dark, imc);
    let lum = step.luminance();
    out.edge = lum;
    out.centerline = lum;
    out.tdz = lum;
    out.approach_steady = lum;
    out.approach_flasher = if imc || step >= LightingStep::Step3 {
        lum
    } else {
        0.0
    };
    out.reil = if rwy.approach_lights.is_present() && !imc {
        lum * 0.75
    } else {
        lum
    };
    out.reciprocal_reil = out.reil;
}

fn auto_tower_step(env: &LightingEnvironment, dark: bool, imc: bool) -> LightingStep {
    if env.visibility_m < 1_600.0 || env.in_cloud_fraction > 0.25 {
        LightingStep::Step5
    } else if imc {
        if dark {
            LightingStep::Step3
        } else {
            LightingStep::Step4
        }
    } else if env.sun_elevation_deg > -6.0 {
        // Civil twilight (0 deg .. -6 deg)
        LightingStep::Step3
    } else {
        LightingStep::Step2
    }
}

fn apply_untowered_auto(
    policy: AirportLightingPolicy,
    dark: bool,
    imc: bool,
    out: &mut RunwayLightGroupLevels,
) {
    let has_pcl = policy.pcl_freq_khz.is_some();
    let vgsi_is_pcl = has_pcl && policy.pcl_groups.contains(LightGroupMask::VGSI);
    let vgsi_dusk_only = policy.schedule == LightingSchedule::DuskToDawn;
    if !vgsi_is_pcl && (!vgsi_dusk_only || dark || imc) {
        let vgsi_lum = if dark && !imc { 0.72 } else { 1.0 };
        out.vgsi = vgsi_lum;
        out.reciprocal_vgsi = vgsi_lum;
    }
    if !dark && !imc {
        return;
    }
    // Dusk-to-dawn photocell or non-PCL untowered lighted fields illuminate at Step 3 after sunset.
    let dusk_photocell = policy.schedule == LightingSchedule::DuskToDawn
        || (policy.schedule == LightingSchedule::Unknown && !has_pcl);
    if dusk_photocell {
        let lum = LightingStep::Step3.luminance();
        if !policy.pcl_groups.contains(LightGroupMask::EDGE) {
            out.edge = lum;
        }
        if !policy.pcl_groups.contains(LightGroupMask::APPROACH) {
            out.approach_steady = lum;
            out.approach_flasher = if imc { lum } else { 0.0 };
        }
        if !policy.pcl_groups.contains(LightGroupMask::REIL) {
            out.reil = lum;
            out.reciprocal_reil = lum;
        }
        if !policy.pcl_groups.contains(LightGroupMask::CENTERLINE) {
            out.centerline = lum;
        }
        if !policy.pcl_groups.contains(LightGroupMask::TDZ) {
            out.tdz = lum;
        }
    }
}

fn apply_pcl_level(
    policy: AirportLightingPolicy,
    level: PclLevel,
    out: &mut RunwayLightGroupLevels,
) {
    let (step, reil_lum, flash_lum) = match level {
        PclLevel::Low => (LightingStep::Step1, 0.0, 0.0),
        PclLevel::Medium => (LightingStep::Step3, LightingStep::Step3.luminance(), 0.0),
        PclLevel::High => (
            LightingStep::Step5,
            LightingStep::Step5.luminance(),
            LightingStep::Step5.luminance(),
        ),
    };
    let lum = step.luminance();
    let groups = if policy.pcl_groups.is_empty() {
        LightGroupMask::ALL
    } else {
        policy.pcl_groups
    };
    if groups.contains(LightGroupMask::EDGE) {
        out.edge = out.edge.max(lum);
    }
    if groups.contains(LightGroupMask::CENTERLINE) {
        out.centerline = out.centerline.max(lum);
    }
    if groups.contains(LightGroupMask::TDZ) {
        out.tdz = out.tdz.max(lum);
    }
    if groups.contains(LightGroupMask::APPROACH) {
        out.approach_steady = out.approach_steady.max(lum);
        out.approach_flasher = out.approach_flasher.max(flash_lum);
    }
    if groups.contains(LightGroupMask::REIL) {
        out.reil = out.reil.max(reil_lum);
        out.reciprocal_reil = out.reciprocal_reil.max(reil_lum);
    }
    if groups.contains(LightGroupMask::VGSI) {
        out.vgsi = out.vgsi.max(lum);
        out.reciprocal_vgsi = out.reciprocal_vgsi.max(lum);
    }
}

fn apply_continuous_groups(
    rwy: &LandingRunwayGeometry,
    policy: AirportLightingPolicy,
    dark: bool,
    out: &mut RunwayLightGroupLevels,
) {
    let cont = policy.continuous_groups;
    if cont.is_empty() {
        return;
    }
    let vgsi_lum = if dark { 0.72 } else { 1.0 };
    if cont.contains(LightGroupMask::VGSI) {
        out.vgsi = out.vgsi.max(vgsi_lum);
        out.reciprocal_vgsi = out.reciprocal_vgsi.max(vgsi_lum);
    }
    if cont.contains(LightGroupMask::EDGE)
        && (dark || policy.schedule == LightingSchedule::Continuous)
    {
        out.edge = out.edge.max(LightingStep::Step1.luminance());
    }
    let _ = rwy;
}

fn gate_installed(
    rwy: &LandingRunwayGeometry,
    levels: RunwayLightGroupLevels,
) -> RunwayLightGroupLevels {
    let has_edge = rwy.is_lighted();
    let has_als = rwy.approach_lights.is_present();
    let has_flash = rwy.approach_lights.has_sequenced_flashers();
    RunwayLightGroupLevels {
        edge: if has_edge { levels.edge } else { 0.0 },
        centerline: if rwy.has_centerline_lights {
            levels.centerline
        } else {
            0.0
        },
        tdz: if rwy.has_tdz_lights { levels.tdz } else { 0.0 },
        approach_steady: if has_als { levels.approach_steady } else { 0.0 },
        approach_flasher: if has_flash {
            levels.approach_flasher
        } else {
            0.0
        },
        reil: if rwy.has_reil { levels.reil } else { 0.0 },
        vgsi: if rwy.vgsi.is_present() {
            levels.vgsi
        } else {
            0.0
        },
        reciprocal_vgsi: if rwy.reciprocal_vgsi.is_present() {
            levels.reciprocal_vgsi
        } else {
            0.0
        },
        reciprocal_reil: if rwy.reciprocal_has_reil {
            levels.reciprocal_reil
        } else {
            0.0
        },
    }
}
