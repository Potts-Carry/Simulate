//! Optional initial-condition overrides applied before JSBSim runs its first frame:
//! non-standard atmosphere, fuel per tank, payload per station, gear, and flaps.

use std::collections::BTreeSet;

use jsbsim::Fdm;

use super::{BLOCK, JsbsimFdmBlock, JsbsimFdmConfig, SystemControls, fdm_error};
use crate::BlockError;

const KELVIN_TO_RANKINE: f64 = 1.8;
const PA_TO_PSF: f64 = 0.020_885_434_233_15;
const POUNDS_PER_KG: f64 = 2.204_622_621_848_775_7;
const MIN_ISA_OFFSET_K: f64 = -100.0;
const MAX_ISA_OFFSET_K: f64 = 100.0;
const MIN_SEA_LEVEL_PRESSURE_PA: f64 = 50_000.0;
const MAX_SEA_LEVEL_PRESSURE_PA: f64 = 150_000.0;
const CAPACITY_TOLERANCE_LBS: f64 = 1e-6;
const MAX_GEAR_UNITS: usize = 16;

/// Initial day, loading, and configuration overrides applied when building a [`JsbsimFdmBlock`].
///
/// Leaving a field at its default preserves the aircraft XML defaults and the standard
/// [`SystemControls`] for the chosen engine start mode.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StartConditions {
    /// ISA temperature deviation in kelvin (same step size as degrees Celsius), applied to
    /// `atmosphere/delta-T`. Must lie in `-100.0..=100.0`.
    pub isa_temp_offset_k: Option<f64>,
    /// Sea-level atmospheric pressure in pascals, applied to `atmosphere/P-sl-psf`.
    /// Must lie in `50_000.0..=150_000.0`.
    pub sea_level_pressure_pa: Option<f64>,
    /// Per-tank initial fuel mass as `(tank_index, kg)`, applied to
    /// `propulsion/tank[n]/contents-lbs`. Unlisted tanks keep their XML contents.
    pub fuel_tanks_kg: Vec<(usize, f64)>,
    /// Per-station initial payload mass as `(station_index, kg)`, applied to
    /// `inertia/pointmass-weight-lbs[n]`. Unlisted stations keep their XML weights.
    pub payload_kg: Vec<(usize, f64)>,
    /// Initial landing-gear selector state (`true` down, `false` up).
    /// `None` keeps the [`SystemControls`] default (`true`).
    pub gear_down: Option<bool>,
    /// Initial normalized flap setting in `0.0..=1.0`. Sets [`SystemControls::flaps_norm`]
    /// and synchronizes `fcs/flap-pos-norm` so flaps begin deployed rather than slewing from `0.0`.
    pub flaps_norm: Option<f64>,
}

fn out_of_range(input: &'static str, detail: String) -> BlockError {
    BlockError::InputOutOfRange {
        block: BLOCK,
        input,
        detail,
    }
}

fn validate_entries(entries: &[(usize, f64)], input: &'static str) -> Result<(), BlockError> {
    let mut seen = BTreeSet::new();
    for &(idx, kg) in entries {
        if !seen.insert(idx) {
            return Err(out_of_range(input, format!("duplicate index {idx}")));
        }
        if !kg.is_finite() || kg < 0.0 {
            return Err(out_of_range(
                input,
                format!("index {idx} mass {kg} kg must be finite and non-negative"),
            ));
        }
    }
    Ok(())
}

fn write_required(
    fdm: &mut Fdm,
    path: &str,
    input: &'static str,
    value: f64,
) -> Result<(), BlockError> {
    let node = fdm
        .node(path)
        .map_err(fdm_error)?
        .ok_or_else(|| out_of_range(input, format!("aircraft has no property {path}")))?;
    fdm.write_node(node, value).map_err(fdm_error)?;
    Ok(())
}

impl StartConditions {
    /// Checks that every override is finite, within physical bounds, and free of duplicate indices.
    pub(super) fn validate(&self) -> Result<(), BlockError> {
        if let Some(dt) = self.isa_temp_offset_k
            && (!dt.is_finite() || !(MIN_ISA_OFFSET_K..=MAX_ISA_OFFSET_K).contains(&dt))
        {
            return Err(out_of_range(
                "isa_temp_offset_k",
                format!("{dt} K is outside {MIN_ISA_OFFSET_K}..={MAX_ISA_OFFSET_K}"),
            ));
        }
        if let Some(p) = self.sea_level_pressure_pa
            && (!p.is_finite()
                || !(MIN_SEA_LEVEL_PRESSURE_PA..=MAX_SEA_LEVEL_PRESSURE_PA).contains(&p))
        {
            return Err(out_of_range(
                "sea_level_pressure_pa",
                format!(
                    "{p} Pa is outside {MIN_SEA_LEVEL_PRESSURE_PA}..={MAX_SEA_LEVEL_PRESSURE_PA}"
                ),
            ));
        }
        if let Some(flaps) = self.flaps_norm
            && (!flaps.is_finite() || !(0.0..=1.0).contains(&flaps))
        {
            return Err(out_of_range(
                "flaps_norm",
                format!("{flaps} is outside 0.0..=1.0"),
            ));
        }
        validate_entries(&self.fuel_tanks_kg, "fuel_tanks_kg")?;
        validate_entries(&self.payload_kg, "payload_kg")?;
        Ok(())
    }

    /// Applies initial gear and flap overrides to the latched [`SystemControls`].
    pub(super) fn apply_to_system(&self, mut system: SystemControls) -> SystemControls {
        if let Some(down) = self.gear_down {
            system.gear_down = down;
        }
        if let Some(flaps) = self.flaps_norm {
            system.flaps_norm = flaps;
        }
        system
    }

    /// Applies atmosphere, fuel, payload, gear-unit, and flap-position overrides to `fdm` before
    /// `run_ic()`.
    pub(super) fn apply_to_fdm(&self, fdm: &mut Fdm) -> Result<(), BlockError> {
        if let Some(dt_k) = self.isa_temp_offset_k {
            write_required(
                fdm,
                "atmosphere/delta-T",
                "isa_temp_offset_k",
                dt_k * KELVIN_TO_RANKINE,
            )?;
        }
        if let Some(p_pa) = self.sea_level_pressure_pa {
            write_required(
                fdm,
                "atmosphere/P-sl-psf",
                "sea_level_pressure_pa",
                p_pa * PA_TO_PSF,
            )?;
        }
        for &(idx, kg) in &self.fuel_tanks_kg {
            let path = format!("propulsion/tank[{idx}]/contents-lbs");
            let node = fdm.node(&path).map_err(fdm_error)?.ok_or_else(|| {
                out_of_range("fuel_tanks_kg", format!("aircraft has no fuel tank {idx}"))
            })?;
            let lbs = kg * POUNDS_PER_KG;
            fdm.write_node(node, lbs).map_err(fdm_error)?;
            let actual = fdm.read_node(node).map_err(fdm_error)?;
            if actual + CAPACITY_TOLERANCE_LBS < lbs {
                return Err(out_of_range(
                    "fuel_tanks_kg",
                    format!(
                        "tank {idx} capacity is {:.2} kg, cannot load {kg:.2} kg",
                        actual / POUNDS_PER_KG
                    ),
                ));
            }
        }
        for &(idx, kg) in &self.payload_kg {
            let path = format!("inertia/pointmass-weight-lbs[{idx}]");
            let node = fdm.node(&path).map_err(fdm_error)?.ok_or_else(|| {
                out_of_range(
                    "payload_kg",
                    format!("aircraft has no payload station {idx}"),
                )
            })?;
            fdm.write_node(node, kg * POUNDS_PER_KG)
                .map_err(fdm_error)?;
        }
        if let Some(down) = self.gear_down {
            let pos = if down { 1.0 } else { 0.0 };
            for leg in 0..MAX_GEAR_UNITS {
                let path = format!("gear/unit[{leg}]/pos-norm");
                if let Some(node) = fdm.node(&path).map_err(fdm_error)? {
                    fdm.write_node(node, pos).map_err(fdm_error)?;
                }
            }
        }
        if let Some(flaps) = self.flaps_norm
            && let Some(node) = fdm.node("fcs/flap-pos-norm").map_err(fdm_error)?
        {
            // Kinematic flap components sample their output property, so writing
            // flap-pos-norm alongside flap-cmd-norm starts them already deployed.
            fdm.write_node(node, flaps).map_err(fdm_error)?;
        }
        Ok(())
    }
}

impl JsbsimFdmBlock {
    /// [`Self::new`] with non-default [`StartConditions`] applied before the initial
    /// conditions run.
    pub fn new_with_start(
        config: &JsbsimFdmConfig<'_>,
        start: &StartConditions,
    ) -> Result<Self, BlockError> {
        Self::build(config, None, start)
    }

    /// [`Self::new_on_terrain`] with non-default [`StartConditions`] applied before the
    /// initial conditions run.
    pub fn new_on_terrain_with_start(
        config: &JsbsimFdmConfig<'_>,
        terrain_elevation_m: f64,
        start: &StartConditions,
    ) -> Result<Self, BlockError> {
        if !terrain_elevation_m.is_finite() {
            return Err(out_of_range(
                "terrain_elevation_m",
                format!("{terrain_elevation_m} is not finite"),
            ));
        }
        Self::build(config, Some(terrain_elevation_m), start)
    }
}
