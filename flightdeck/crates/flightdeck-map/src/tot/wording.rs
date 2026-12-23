//! The words and numbers a cockpit strip shows for a time on target.

use serde::{Deserialize, Serialize};

use super::{MAX_REQUIRED_GS_KT, TotGuidance, TotPhase, format_clock};

/// Guidance in words: speed on the left, time on the right, and the target below.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotWords {
    /// What to do about the speed.
    pub speed_title: String,
    /// The change of speed, or the speed needed.
    pub speed_value: String,
    /// What the time is.
    pub time_title: String,
    /// The amount of time.
    pub time_value: String,
    /// The target and its time.
    pub target: String,
    /// All of it as one sentence for a screen reader.
    pub spoken: String,
}

pub(super) fn words(guidance: &TotGuidance, utc_offset_s: i32) -> TotWords {
    let (speed_title, speed_value) = speed(guidance);
    let (time_title, time_value) = time(guidance);
    let target = format!(
        "{} at {}",
        guidance.ident,
        format_clock(guidance.tot_utc_s, utc_offset_s)
    );
    TotWords {
        spoken: format!("{speed_title} {speed_value}. {time_title} {time_value}. {target}."),
        speed_title: speed_title.to_owned(),
        speed_value,
        time_title: time_title.to_owned(),
        time_value,
        target,
    }
}

/// `0:45 late`, `1:10 early` or `on time`.
pub(super) fn deviation(eta_error_s: f64) -> String {
    match late_or_early(eta_error_s) {
        "On time" => "on time".to_owned(),
        side => format!("{} {}", duration(eta_error_s), side.to_lowercase()),
    }
}

fn speed(guidance: &TotGuidance) -> (&'static str, String) {
    let delta = || {
        guidance
            .delta_gs_kt
            .map_or_else(|| "–".to_owned(), |kt| format!("{} kt", signed(kt)))
    };
    match guidance.phase {
        TotPhase::FixCrossed => ("Crossed", guidance.ident.clone()),
        TotPhase::Missed => ("Time passed", guidance.ident.clone()),
        _ if guidance.is_unable => ("Unable", format!("over {MAX_REQUIRED_GS_KT:.0} kt")),
        TotPhase::SpeedUp => ("Speed up", delta()),
        TotPhase::SlowDown => ("Slow down", delta()),
        TotPhase::OnSpeed => ("On speed", delta()),
        TotPhase::Planning => (
            "Required GS",
            guidance
                .required_gs_kt
                .map_or_else(|| "–".to_owned(), |kt| format!("{kt:.0} kt")),
        ),
    }
}

fn time(guidance: &TotGuidance) -> (&'static str, String) {
    match (guidance.phase, guidance.eta_error_s) {
        (TotPhase::Missed, _) => ("Overdue", duration(guidance.remaining_s)),
        (TotPhase::Planning, _) | (_, None) => ("Time left", duration(guidance.remaining_s)),
        (_, Some(error)) => (late_or_early(error), duration(error)),
    }
}

fn late_or_early(error_s: f64) -> &'static str {
    match whole(error_s) {
        0 => "On time",
        s if s > 0 => "Late",
        _ => "Early",
    }
}

fn signed(kt: f64) -> String {
    match whole(kt) {
        0 => "0".to_owned(),
        n if n > 0 => format!("+{n}"),
        n => format!("−{}", n.unsigned_abs()),
    }
}

/// `M:SS` under an hour and `H:MM:SS` above, whatever the sign.
fn duration(seconds: f64) -> String {
    let total = whole(seconds).unsigned_abs();
    let (h, m, s) = (total / 3_600, total % 3_600 / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn whole(value: f64) -> i64 {
    value.round() as i64
}
