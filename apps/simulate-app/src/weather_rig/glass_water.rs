//! Water reaching and leaving the cockpit glass.
//!
//! Glass standing in rain catches only what falls on it. Moving glass also sweeps up the
//! water hanging in the air ahead, so the same shower wets it several times faster in
//! cruise than on the ramp. Cloud droplets are light enough to follow the air around the
//! canopy, and only a small part of them, more at speed, reaches the glass.

use sim_atmosphere::{AtmosphereSample, WeatherState};
use sim_render::{WindshieldEquipment, WindshieldOpticsFrame, WindshieldWiperMode};

use super::WeatherRig;
use super::render_data::WindshieldFlightInputs;

/// Catch that wets about two thirds of the glass, millimetres per hour.
const WETTING_CATCH_MM_H: f64 = 12.0;
/// Share of the slipstream that also carries rain onto the glass. Rain falls into the
/// slipstream from outside, so it never reaches the full speed of the air.
const PROPWASH_CATCH_SHARE: f64 = 0.45;
/// Water freezes on impact below this air temperature, and the icing model has it.
const FREEZING_K: f64 = 273.15;

/// Air meeting the windshield.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassAir {
    /// Airspeed of the vehicle, metres per second.
    pub tas_m_s: f64,
    /// Added speed of the propeller slipstream over the glass, metres per second.
    pub propwash_m_s: f64,
}

/// Depth of water arriving on glass inclined `tilt_deg` from level, millimetres per hour.
#[must_use]
pub(super) fn water_catch_mm_h(sample: &AtmosphereSample, air: GlassAir, tilt_deg: f32) -> f64 {
    let weather = &sample.weather;
    let (facing, level) = f64::from(tilt_deg).to_radians().sin_cos();
    let speed =
        (air.tas_m_s.max(0.0) + PROPWASH_CATCH_SHARE * air.propwash_m_s.max(0.0)).min(340.0);
    let sweep_m_s = speed * facing;
    rain_catch_mm_h(weather, sweep_m_s, level) + cloud_catch_mm_h(sample, sweep_m_s)
}

/// Marshall and Palmer: rain at `R` mm/h holds `0.072 R^0.88` grams in a cubic metre.
fn rain_catch_mm_h(weather: &WeatherState, sweep_m_s: f64, level: f64) -> f64 {
    if !weather.precip_kind.wets_windshield() {
        return 0.0;
    }
    let rate = weather.precip_rate_mm_h.clamp(0.0, 200.0);
    let water_kg_m3 = 0.072e-3 * rate.powf(0.88);
    rate * level + water_kg_m3 * sweep_m_s * 3_600.0
}

/// The heavier a droplet and the faster the glass, the less it follows the air aside.
fn cloud_catch_mm_h(sample: &AtmosphereSample, sweep_m_s: f64) -> f64 {
    if sample.temperature_k < FREEZING_K {
        return 0.0;
    }
    let droplet_m = sample
        .weather
        .median_volumetric_diameter_um
        .clamp(0.0, 60.0)
        * 1.0e-6;
    let stopping = 1_000.0 * droplet_m * droplet_m * sweep_m_s / (18.0 * 1.8e-5);
    let caught = stopping / (stopping + 0.6);
    sample.weather.liquid_water_content_kg_m3.clamp(0.0, 0.005) * sweep_m_s * caught * 3_600.0
}

/// Wet share of the glass after `dt_s`, moving toward what `catch_mm_h` can sustain.
#[must_use]
pub(super) fn wetness_after(wetness: f32, catch_mm_h: f64, air: GlassAir, dt_s: f64) -> f32 {
    let sustained = 1.0 - (-catch_mm_h.max(0.0) / WETTING_CATCH_MM_H).exp();
    let now = f64::from(wetness);
    let next = if sustained > now {
        now + (sustained - now) * (1.0 - (-(0.20 + catch_mm_h / 40.0) * dt_s).exp())
    } else {
        // Shear strips the film. Still air leaves it to run down and evaporate.
        let stripped = 0.08 + (air.tas_m_s + air.propwash_m_s).clamp(0.0, 90.0) / 140.0;
        (now - stripped * dt_s).max(sustained)
    };
    next.clamp(0.0, 1.0) as f32
}

impl WeatherRig {
    /// Advances windshield water, wiper, and defroster clocks by `dt_s`.
    pub fn step_visuals(&mut self, dt_s: f64, sample: &AtmosphereSample, air: GlassAir) {
        if !dt_s.is_finite() || dt_s <= 0.0 {
            return;
        }
        let dt = dt_s as f32;
        self.sim_time_s = (self.sim_time_s + dt).rem_euclid(3_600.0);
        let caught = water_catch_mm_h(sample, air, self.equipment.windshield_tilt_deg);
        self.glass_catch_mm_h = caught as f32;
        self.windshield_wetness = wetness_after(self.windshield_wetness, caught, air, dt_s);
        self.wiper.step(dt, (caught / 18.0).clamp(0.0, 1.0) as f32);
        if self.anti_ice.windshield_heat {
            self.defrost_progress = (self.defrost_progress + 0.14 * dt).clamp(0.0, 1.0);
        } else {
            self.defrost_progress = (self.defrost_progress - 0.08 * dt).max(0.0);
        }
    }

    /// Glass state for the shader and the drop solver, gated by the hardware fitted.
    pub(super) fn windshield_optics_frame(
        &self,
        glass: WindshieldFlightInputs,
    ) -> WindshieldOpticsFrame {
        let eq = glass.equipment;
        let has_glass = eq != WindshieldEquipment::OPEN_UAV;
        let wiper_mode = if has_glass && eq.has_wiper {
            self.wiper.mode
        } else {
            WindshieldWiperMode::Off
        };
        WindshieldOpticsFrame {
            equipment: eq,
            wetness: if has_glass {
                self.windshield_wetness
            } else {
                0.0
            },
            catch_mm_h: if has_glass {
                self.glass_catch_mm_h
            } else {
                0.0
            },
            rime_frost: if has_glass {
                self.latest_icing.windshield_frost
            } else {
                0.0
            },
            glaze_ice: if has_glass {
                self.latest_icing.windshield_glaze
            } else {
                0.0
            },
            defrost_progress: if eq.has_defroster {
                self.defrost_progress
            } else {
                0.0
            },
            propwash_m_s: glass.propwash_m_s,
            prop_swirl_rad_s: glass.prop_swirl_rad_s,
            engine_vibration: glass.engine_vibration,
            glass_gravity_tan: glass.glass_gravity_tan,
            glass_airflow_tan: glass.glass_airflow_tan,
            wiper_mode,
            wiper_angle_rad: if eq.has_wiper {
                self.wiper.angle_rad
            } else {
                0.0
            },
            wiper_sweep_norm: if eq.has_wiper {
                self.wiper.sweep_norm
            } else {
                0.0
            },
            wiper_sweep_dir: if eq.has_wiper {
                self.wiper.sweep_dir
            } else {
                0.0
            },
            wiper_wake_strength: if eq.has_wiper {
                self.wiper.wake_strength
            } else {
                0.0
            },
            clear_view_screen: eq.has_clear_view_screen && self.clear_view_screen,
            rain_repellent: eq.supports_rain_repellent && self.rain_repellent,
            reset_epoch: self.reset_epoch,
            glass_cutoff_m: glass.glass_cutoff_m,
        }
    }
}

#[cfg(test)]
mod tests {
    use sim_atmosphere::PrecipitationKind;

    use super::super::render_data::CLEAR_SAMPLE;
    use super::*;

    const PARKED: GlassAir = GlassAir {
        tas_m_s: 0.0,
        propwash_m_s: 0.0,
    };
    const CRUISE: GlassAir = GlassAir {
        tas_m_s: 62.0,
        propwash_m_s: 0.0,
    };

    fn shower(rate_mm_h: f64) -> AtmosphereSample {
        let mut sample = CLEAR_SAMPLE;
        sample.weather.precip_kind = PrecipitationKind::Rain;
        sample.weather.precip_rate_mm_h = rate_mm_h;
        sample
    }

    fn settled(sample: &AtmosphereSample, air: GlassAir) -> f32 {
        let caught = water_catch_mm_h(sample, air, 42.0);
        (0..1_200).fold(0.0, |wet, _| wetness_after(wet, caught, air, 0.05))
    }

    #[test]
    fn the_same_shower_wets_moving_glass_much_faster_than_parked_glass() {
        let light = shower(2.5);
        assert!(
            water_catch_mm_h(&light, CRUISE, 42.0) > 6.0 * water_catch_mm_h(&light, PARKED, 42.0)
        );
        assert!(settled(&light, PARKED) < 0.25);
        assert!(settled(&light, CRUISE) > 0.6);
        assert!(settled(&shower(25.0), PARKED) > 0.6);
    }

    #[test]
    fn run_up_behind_a_nose_propeller_catches_more_rain_than_idle() {
        let run_up = GlassAir {
            propwash_m_s: 30.0,
            ..PARKED
        };
        let rain = shower(10.0);
        assert!(
            water_catch_mm_h(&rain, run_up, 42.0) > 2.0 * water_catch_mm_h(&rain, PARKED, 42.0)
        );
    }

    #[test]
    fn warm_cloud_mists_glass_in_flight_and_freezing_cloud_is_left_to_icing() {
        let mut cloud = CLEAR_SAMPLE;
        cloud.weather.liquid_water_content_kg_m3 = 0.4e-3;
        cloud.weather.median_volumetric_diameter_um = 20.0;
        let misted = settled(&cloud, CRUISE);
        assert!((0.1..0.6).contains(&misted), "misted {misted}");
        assert_eq!(settled(&cloud, PARKED), 0.0);
        cloud.temperature_k = 265.0;
        assert_eq!(settled(&cloud, CRUISE), 0.0);
    }

    #[test]
    fn glass_dries_after_the_rain_and_dries_faster_in_flight() {
        let after = |air| wetness_after(0.9, 0.0, air, 1.0);
        assert!(after(CRUISE) < after(PARKED) && after(PARKED) < 0.9);
        assert_eq!(wetness_after(0.05, 0.0, CRUISE, 1.0), 0.0);
    }
}
