//! Deterministic FAA/ICAO NOTAM contraction expander.

use super::DecodedAviationReport;

pub(super) fn decode_notam_report(raw_notam: &str) -> DecodedAviationReport {
    DecodedAviationReport {
        decoded_text: expand_contractions(raw_notam.trim()),
        fields: Vec::new(),
    }
}

pub(super) fn expand_contractions(text: &str) -> String {
    let mut out = Vec::new();
    for tok in text.split_whitespace() {
        let no_lead = tok.trim_start_matches(['(', '[', '"', '\'']);
        let lead_len = tok.len().saturating_sub(no_lead.len());
        let lead = tok.get(0..lead_len).unwrap_or("");
        let core = no_lead.trim_end_matches([',', ';', '.', ')', ']', '"', '\'']);
        let trail = no_lead.get(core.len()..).unwrap_or("");
        let upper = core.to_ascii_uppercase();
        let replaced = match upper.as_str() {
            "RWY" => "Runway",
            "RWYS" => "Runways",
            "TWY" => "Taxiway",
            "TWYS" => "Taxiways",
            "CLSD" => "Closed",
            "U/S" | "US" => "Unserviceable",
            "OTS" => "Out of Service",
            "WIP" => "Work in Progress",
            "DLY" => "Daily",
            "PERM" => "Permanent",
            "BTN" => "Between",
            "EXC" => "Except",
            "WI" => "Within",
            "SFC" => "Surface",
            "LGT" => "Lighting",
            "LGTD" => "Lighted",
            "APCH" => "Approach",
            "OBST" => "Obstruction",
            "TDZ" => "Touchdown Zone",
            "ACT" => "Active",
            "UNL" => "Unlimited",
            "BLW" => "Below",
            "ABV" => "Above",
            "TIL" => "Until",
            "WEF" => "Effective",
            "XNG" => "Crossing",
            "MAINT" => "Maintenance",
            "UNAVBL" => "Unavailable",
            "AVBL" => "Available",
            "THR" => "Threshold",
            "DEP" => "Departure",
            "ARR" => "Arrival",
            _ => "",
        };
        if !replaced.is_empty() {
            out.push(format!("{lead}{replaced}{trail}"));
        } else {
            out.push(tok.to_owned());
        }
    }
    out.join(" ")
}
