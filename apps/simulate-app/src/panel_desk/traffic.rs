//! The traffic that installed avionics hear.

use sim_avionics_bay::HeardTraffic;
use sim_core::{SimInstant, TICKS_PER_SECOND, TickSpan};

use crate::flight::Flight;
use crate::supervisor_rig::SupervisorRig;

/// The receiver reports the traffic this often.
const PERIOD: TickSpan = TickSpan::from_ticks(TICKS_PER_SECOND);

/// Gives the receiver of `flight` the aircraft on the `air`, as often as it reports them;
/// `heard` is when it last did.
pub(super) fn hear(heard: &mut Option<SimInstant>, flight: &mut Flight, air: &SupervisorRig) {
    let now = flight.now();
    let recent = |heard: SimInstant| now >= heard && now < heard.advanced(PERIOD);
    if heard.is_some_and(recent) {
        return;
    }
    *heard = Some(now);
    let now_us = now.duration_since(SimInstant::START).as_seconds() * 1e6;
    flight.hear_traffic(traffic(air, now_us));
}

fn traffic(air: &SupervisorRig, now_us: f64) -> Vec<HeardTraffic> {
    let mut heard = Vec::new();
    for handle in air.belief_surveillance().snapshots() {
        let track = handle.snapshot();
        let Some(position) = track.position.as_ref().filter(|_| !track.ownship_shadow) else {
            continue;
        };
        let velocity = track.velocity.as_ref().map(|v| v.value);
        let airborne = track.air_ground.and_then(|state| state.value.is_airborne());
        heard.push(HeardTraffic {
            ident: track.callsign.as_ref().map_or_else(
                || format!("{:06X}", track.key.address),
                |callsign| callsign.value.text.trim().to_owned(),
            ),
            latitude_deg: position.value.latitude_deg,
            longitude_deg: position.value.longitude_deg,
            pressure_altitude_ft: track.pressure_altitude_ft.map(|feet| f64::from(feet.value)),
            geometric_altitude_ft: track
                .geometric_altitude_ft
                .map(|feet| f64::from(feet.value)),
            vertical_speed_fpm: velocity.and_then(|v| v.vertical_rate_fpm).map(f64::from),
            track_deg: velocity.and_then(|v| v.track_angle_deg_true.or(v.heading_deg)),
            ground_speed_kt: velocity.and_then(|v| v.ground_speed_kt),
            on_ground: airborne == Some(false),
            age_s: ((now_us - track.last_observed_at_micros as f64) / 1e6).max(0.0),
        });
    }
    heard
}
