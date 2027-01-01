//! Concise findings for the Receivers page. Wire detail stays in the export.
use crate::{Test, Verdict};

pub(crate) fn summary(test: &Test, verdict: &Verdict, count: u64) -> String {
    let id = test.id.as_str();
    let (label, detail, ok) = match verdict {
        Verdict::Seen => {
            return match id {
                "fisb-fields" if count == 0 => "Rejected weather data saved for review".into(),
                "hold-unknown" => format!("{count} unfamiliar holds saved for review"),
                "unknown-data" => format!("{count} channels saved for review"),
                _ => format!("{count} formats seen. Details in the report."),
            };
        }
        Verdict::NotSeen => return "Not seen".into(),
        Verdict::NotEnoughData { have, need } => {
            let what = match need.as_str() {
                "metar.json" => "a local weather observation",
                "variation.json" => "station variation",
                "adsb.json" => "a traffic reference",
                "aircraft.json" => "the cabin type",
                "advisories.json" => "an advisory archive",
                "tfr.json" => "a restriction archive",
                "radar.json" => "a radar archive",
                "stable UTC clock" => "a steady clock",
                _ if id == "traffic-slots" && need.contains("aircraft") => {
                    return format!("Not enough data: {have} of {need}");
                }
                _ => match id {
                    "ahrs-w5-rate" if *have == 1 => "a second bank angle",
                    "ahrs-w5-rate" => "more turns to distinguish the rates",
                    "fpl-sequencing" => "passage, approach and missed approach",
                    "fpl-gtn-restart" => "a restart and a route reply",
                    "fpl-send-latency" => "the completed send check",
                    _ => return format!("Not enough data: {have} of {} {}", test.needs, test.unit),
                },
            };
            return format!("Not enough data: needs {what}");
        }
        Verdict::Settled { value, .. } => ("Settled", value, true),
        Verdict::Contradicted { why } => ("Contradicted", why, false),
    };
    let text = measurement(id, count, detail, ok);
    format!("{label}: {text}")
}
pub(crate) fn latest_hold(test: &Test, count: u64, answer: &str) -> String {
    format!("Settled: {}", measurement(&test.id, count, answer, true))
}
fn measurement(id: &str, count: u64, detail: &str, ok: bool) -> String {
    let first = detail.split(" / ").next().unwrap_or_default();
    match id {
        "hold-turn" => format!("{first} ({count} checked)"),
        "hold-course" => first.split(" Raw ").next().unwrap_or_default().into(),
        "ahrs-w5-rate" => first.split(" (").next().unwrap_or_default().into(),
        "fpl-constraints-survive" | "fpl-gtn-restart" => {
            let checks = if count == 1 { "check" } else { "checks" };
            format!("{first} in {count} {checks}")
        }
        "gps-5hz" => first.split(", max").next().unwrap_or_default().to_owned(),
        "obs-to-from" => first
            .replace("1 switches", "1 switch")
            .replace("near fix true", "near the fix")
            .replace("near fix false", "away from the fix"),
        "fpl-sequencing" => format!(
            "{count} events, {}",
            if ok {
                "messages saved"
            } else {
                "route cleared"
            }
        ),
        "fpl-send-latency" => {
            let message = detail.rsplit(" / ").next().unwrap_or_default();
            if message.contains(" ms") {
                message.to_owned()
            } else {
                format!("{message} ({count} checked)")
            }
        }
        "alt-check-false-alarms" => pressure_description(first),
        "traffic-slots" if !ok => first.to_owned(),
        "fisb-advisories" | "fisb-tfr" if !ok => format!("{count} checked, {first}"),
        "fisb-products" => format!(
            "{count} product types{}",
            if ok { "" } else { ", damaged data" }
        ),
        "fisb-age" if ok => format!("{count} timestamps checked, none clearly over 5 min ahead"),
        "fisb-segments" if ok => format!(
            "{} rebuilt",
            if count == 1 {
                "1 file".into()
            } else {
                format!("{count} files")
            }
        ),
        "fisb-segments" => format!("segment mismatch in {count} checked"),
        "fisb-text" | "fisb-advisories" | "fisb-tfr" | "fisb-radar" => format!(
            "{count} checked against archive, {}",
            if ok { "matched" } else { "mismatch" }
        ),
        "traffic-slots" => first
            .split_once(", ")
            .map_or_else(|| format!("{count} targets"), |(_, s)| s.into()),
        "link-health" => first.split(", lock").next().unwrap_or_default().to_owned(),
        "boxes" => format!(
            "{count} compared, {}",
            if ok { "stable" } else { "panel data changed" }
        ),
        "gps-only-navigator" => format!(
            "{count} fixes, attitude {}",
            if ok { "not seen" } else { "seen" }
        ),
        "silent-channels" => format!(
            "{count} checked, {}",
            if ok { "all empty" } else { "data returned" }
        ),
        _ => first.to_owned(),
    }
}

pub(crate) fn partial(test: &Test, count: u64, conflicts: u64, why: &str) -> String {
    let plural = if conflicts == 1 { "" } else { "s" };
    let detail = measurement(&test.id, count, why, false);
    format!("Not enough data: {conflicts} conflict{plural} so far: {detail}")
}

fn pressure_description(first: &str) -> String {
    let result = first.split(" [").next().unwrap_or_default();
    let cause = if first.contains("StaticBlocked") {
        "possible blocked static port"
    } else if first.contains("CabinLeak") {
        "possible loss of cabin pressure"
    } else if first.contains("OldSetting") {
        "check pressure setting"
    } else {
        return result.to_owned();
    };
    format!("{cause}, {result}")
}
