//! Cabin observations are for receiver details and recording only.
use crate::fusion::cabin_pressure::{Behaviour, Finding, Monitor};
use flightdeck_ownship::{
    altimetry::{FRESH_MS, Indication, Inputs, pressure_hpa},
    flight_phase::FlightPhase,
};
use serde::Serialize;

#[derive(Default)]
pub(in crate::session) struct Cabin {
    monitor: Monitor,
    device_gps: Option<bool>,
    last: Option<(u64, Finding)>,
}

/// A blank finding means insufficient evidence, including a gap in the window.
#[derive(Serialize)]
pub(in crate::session) struct Details {
    behaviour: Behaviour,
    finding: Option<Finding>,
    delta_ft: Option<f64>,
    differential_psi: Option<f64>,
}

fn sample(input: (Option<f64>, Option<u64>), now: u64) -> Option<(u64, f64)> {
    let (value, time) = input;
    let t = time?;
    (now.checked_sub(t)? <= FRESH_MS).then_some((t, value?))
}

impl Cabin {
    pub(super) fn observe(
        &mut self,
        i: &Inputs,
        tape: &Indication,
        cabin: (Option<f64>, Option<u64>),
        device: bool,
    ) {
        let air = i.phase == FlightPhase::Airborne;
        if !air {
            self.last = None;
        }
        let dial = tape.setting.filter(|s| !s.standard).map(|s| s.hpa);
        self.monitor.setting(i.now, dial);
        let Some((ms, gps)) = i.gps else { return };
        if self
            .device_gps
            .replace(device)
            .is_some_and(|was| was != device)
        {
            self.monitor.interrupt();
            self.last = None;
        }
        let Some((t, height)) = sample(cabin, i.now).filter(|(t, _)| ms.abs_diff(*t) <= 500) else {
            return;
        };
        let panel = i
            .panel
            .filter(|(u, _)| {
                t.abs_diff(*u) <= 500
                    && ms.abs_diff(*u) <= 500
                    && i.now.checked_sub(*u).is_some_and(|age| age <= FRESH_MS)
            })
            .map(|p| p.1);
        if let Some(e) = self.monitor.observe(ms, gps, height, panel, air) {
            self.last = e.finding.map(|f| (ms, f));
        }
    }

    pub(in crate::session) fn details(
        &self,
        now: u64,
        cabin: (Option<f64>, Option<u64>),
        panel: Option<(u64, f64)>,
    ) -> Details {
        let behaviour = self.monitor.behaviour();
        let pair = sample(cabin, now).zip(panel).filter(|((t, _), (u, _))| {
            t.abs_diff(*u) <= 500 && now.checked_sub(*u).is_some_and(|v| v <= FRESH_MS)
        });
        let finding = self
            .last
            .filter(|(t, _)| now.checked_sub(*t).is_some_and(|age| age <= 2200))
            .map(|(_, f)| f);
        Details {
            behaviour,
            finding,
            delta_ft: pair
                .filter(|_| behaviour == Behaviour::Outside)
                .map(|((_, c), (_, p))| c - p),
            differential_psi: pair
                .filter(|_| behaviour == Behaviour::Pressurized)
                .map(|((_, c), (_, p))| (pressure_hpa(c) - pressure_hpa(p)) * 0.014_503_774),
        }
    }
}
