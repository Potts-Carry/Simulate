//! Report codes in plain words. A code that is not known is kept as it was sent.

/// Weather groups of a METAR or TAF, such as `-RA BR`: "light rain, mist".
pub(crate) fn present_weather(groups: &str) -> String {
    groups
        .split_whitespace()
        .map(|group| weather_group(group).unwrap_or_else(|| group.to_owned()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Intensity in a pilot report, such as `LGT-MOD CHOP`: "light to moderate chop".
pub(crate) fn reported_intensity(code: &str) -> String {
    code.split_whitespace()
        .map(|part| {
            part.split('-')
                .map(intensity)
                .collect::<Vec<_>>()
                .join(" to ")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn intensity(code: &str) -> String {
    match code {
        "NEG" => "none",
        "SMTH" => "smooth",
        "TRC" | "TRACE" => "trace",
        "LGT" => "light",
        "MOD" => "moderate",
        "HVY" => "heavy",
        "SEV" => "severe",
        "EXTRM" | "EXTM" | "EXTREME" => "extreme",
        "OCNL" => "occasional",
        "INTMT" => "intermittent",
        "CONS" => "continuous",
        "CLR" => "clear",
        "MX" | "MXD" => "mixed",
        other => return other.to_lowercase(),
    }
    .to_owned()
}

fn weather_group(group: &str) -> Option<String> {
    match group {
        "NSW" => return Some("no significant weather".to_owned()),
        "+FC" => return Some("tornado".to_owned()),
        _ => {}
    }
    let (strength, rest) = match group.split_at_checked(1)? {
        ("-", rest) => ("light ", rest),
        ("+", rest) => ("heavy ", rest),
        _ => ("", group),
    };
    let (rest, nearby) = rest
        .strip_prefix("VC")
        .map_or((rest, ""), |rest| (rest, " nearby"));
    let (descriptor, rest) = match rest.split_at_checked(2)? {
        (code @ ("MI" | "PR" | "BC" | "DR" | "BL" | "SH" | "TS" | "FZ"), rest) => (code, rest),
        _ => ("", rest),
    };
    let falling = phenomena(rest)?;
    let falling = (!falling.is_empty()).then(|| format!("{strength}{}", falling.join(" and ")));
    let words = match (descriptor, falling) {
        ("TS", None) => "thunderstorm".to_owned(),
        ("TS", Some(falling)) => format!("thunderstorm with {falling}"),
        ("SH", None) => "showers".to_owned(),
        ("SH", Some(falling)) => format!("{falling} showers"),
        (_, None) => return None,
        ("", Some(falling)) => falling,
        ("BC", Some(falling)) => format!("patches of {falling}"),
        (code, Some(_)) => {
            let manner = match code {
                "MI" => "shallow",
                "PR" => "partial",
                "DR" => "drifting",
                "BL" => "blowing",
                _ => "freezing",
            };
            format!("{strength}{manner} {}", phenomena(rest)?.join(" and "))
        }
    };
    Some(words + nearby)
}

/// Two-letter phenomena written without a separator.
fn phenomena(mut codes: &str) -> Option<Vec<&'static str>> {
    let mut words = Vec::new();
    while !codes.is_empty() {
        let (code, rest) = codes.split_at_checked(2)?;
        words.push(match code {
            "DZ" => "drizzle",
            "RA" => "rain",
            "SN" => "snow",
            "SG" => "snow grains",
            "IC" => "ice crystals",
            "PL" => "ice pellets",
            "GR" => "hail",
            "GS" => "small hail",
            "UP" => "unknown precipitation",
            "BR" => "mist",
            "FG" => "fog",
            "FU" => "smoke",
            "VA" => "volcanic ash",
            "DU" => "dust",
            "SA" => "sand",
            "HZ" => "haze",
            "PY" => "spray",
            "PO" => "dust whirls",
            "SQ" => "squalls",
            "FC" => "funnel cloud",
            "SS" => "sandstorm",
            "DS" => "dust storm",
            _ => return None,
        });
        codes = rest;
    }
    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_groups_become_words() {
        for (code, words) in [
            ("-RA BR", "light rain, mist"),
            ("RA", "rain"),
            ("+TSRA", "thunderstorm with heavy rain"),
            ("VCTS", "thunderstorm nearby"),
            ("-SHSN", "light snow showers"),
            ("VCSH", "showers nearby"),
            ("-FZRA", "light freezing rain"),
            ("FZFG", "freezing fog"),
            ("BCFG", "patches of fog"),
            ("BLSN", "blowing snow"),
            ("RASN", "rain and snow"),
            ("+FC", "tornado"),
            ("NSW", "no significant weather"),
        ] {
            assert_eq!(present_weather(code), words, "{code}");
        }
    }

    #[test]
    fn an_unknown_group_is_kept() {
        for code in ["XX", "RAQ", "-", "FZ", "ЖЖ"] {
            assert_eq!(present_weather(code), code);
        }
        assert_eq!(present_weather("RA XX"), "rain, XX");
    }

    #[test]
    fn pilot_report_intensities_become_words() {
        assert_eq!(reported_intensity("MOD"), "moderate");
        assert_eq!(reported_intensity("LGT-MOD CHOP"), "light to moderate chop");
        assert_eq!(reported_intensity("NEG"), "none");
        assert_eq!(reported_intensity("LGT RIME"), "light rime");
    }
}
