//! Project only selected, fresh panel samples into the typed Indicate group.
use flightdeck_ownship::telemetry::OwnshipState;
use indicate_instrument_state::{AircraftState, DynSample, Stamped, TurnBasis, TurnSample};

pub(super) fn populate(state: &mut AircraftState, own: &OwnshipState, now: u64) {
    let Some(sample) = own.panel_dynamics.filter(|_| state.valid.attitude) else {
        return;
    };
    let Some(age) = crate::session::panel_motion::fresh_age(sample, now) else {
        return;
    };
    let data = DynSample {
        turn: Some(TurnSample {
            basis: TurnBasis::HeadingRate,
            rate_rps: sample.heading_rate_rps as f32,
        }),
        #[cfg(feature = "staging-env")]
        lateral_mps2: sample.lateral_mps2,
        ..DynSample::default()
    };
    state.valid.turn = true;
    state.valid.slip = data.lateral_mps2.is_some();
    state.dynamics = Stamped {
        data: Some(data),
        age_ms: Some(age),
    };
}
