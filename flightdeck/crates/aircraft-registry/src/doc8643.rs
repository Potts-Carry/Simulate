//! Authoritative FAA Order JO 7360.1 aircraft type resolver for civil registry pre-fill.

use flightbag_aircraft::IcaoWtc;

/// Suggested ICAO Item 9 type designator, wake turbulence category, and Item 18 `TYP/` note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doc8643Match {
    /// Four-character ICAO/FAA aircraft type code (or `ZZZZ` when unmatched).
    pub icao_type: String,
    /// ICAO Item 9 wake turbulence category (`L`, `L/M`, `M`, `M/H`, `H`, or `J`).
    pub wake: String,
    /// Suggested Field 18 `TYP/` text when `icao_type == "ZZZZ"`.
    pub typ_description: Option<String>,
}

/// Resolves a registry manufacturer + model string via the FAA Order JO 7360.1 catalog.
#[must_use]
pub fn resolve_icao_type(
    manufacturer: Option<&str>,
    model: Option<&str>,
    _classification: Option<&str>,
) -> Option<Doc8643Match> {
    let mfr_raw = manufacturer.unwrap_or("").trim();
    let model_raw = model.unwrap_or("").trim();
    if mfr_raw.is_empty() && model_raw.is_empty() {
        return None;
    }

    if let Some(hit) = flightbag_aircraft::builtin().resolve_manufacturer_model(
        (!mfr_raw.is_empty()).then_some(mfr_raw),
        (!model_raw.is_empty()).then_some(model_raw),
    ) {
        let wake = match hit.record.icao_wtc {
            IcaoWtc::Unspecified => "L",
            other => other.as_code(),
        };
        return Some(Doc8643Match {
            icao_type: hit.record.designator.clone(),
            wake: wake.to_string(),
            typ_description: None,
        });
    }

    let combined = format!("{mfr_raw} {model_raw}").trim().to_ascii_uppercase();
    Some(Doc8643Match {
        icao_type: "ZZZZ".to_string(),
        wake: "L".to_string(),
        typ_description: (!combined.is_empty()).then_some(combined),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_registry_airframes_against_authoritative_jo7360() {
        let cases = [
            ("CESSNA", "R172K", Some("Standard"), "C172", "L"),
            ("CESSNA", "172RG", Some("Standard"), "C72R", "L"),
            ("CESSNA", "R182", Some("Standard"), "C82R", "L"),
            ("CESSNA", "TR182", Some("Standard"), "C82T", "L"),
            ("CESSNA", "P210N", Some("Standard"), "P210", "L"),
            ("CESSNA", "T210N", Some("Standard"), "T210", "L"),
            ("CESSNA", "210N", Some("Standard"), "C210", "L"),
            ("CESSNA", "525A", Some("Standard"), "C25A", "L"),
            ("BEECH", "B350", Some("Standard"), "B350", "L/M"),
            ("BEECH", "B200", Some("Standard"), "BE20", "L/M"),
            ("BEECH", "V35B", Some("Standard"), "BE35", "L"),
            ("PIPER", "PA-28-235", Some("Standard"), "P28B", "L"),
            ("PIPER", "PA-32R-301", Some("Standard"), "P32R", "L"),
            ("MOONEY", "M20K", Some("Standard"), "M20T", "L"),
            ("CIRRUS DESIGN CORP", "SR22T", Some("Standard"), "S22T", "L"),
            ("CIRRUS DESIGN CORP", "SR22", Some("Standard"), "SR22", "L"),
            (
                "VANS AIRCRAFT INC",
                "RV-10",
                Some("Experimental"),
                "RV10",
                "L",
            ),
        ];
        for (mfr, mdl, cls, expected_type, expected_wake) in cases {
            let hit = resolve_icao_type(Some(mfr), Some(mdl), cls).expect("match expected");
            assert_eq!(hit.icao_type, expected_type, "{mfr} {mdl}");
            assert_eq!(hit.wake, expected_wake, "{mfr} {mdl}");
            assert_eq!(hit.typ_description, None, "{mfr} {mdl}");
        }

        let custom = resolve_icao_type(
            Some("CUSTOM BUILDER"),
            Some("MYPLANE-1"),
            Some("Experimental"),
        )
        .expect("ZZZZ fallback");
        assert_eq!(custom.icao_type, "ZZZZ");
        assert_eq!(custom.wake, "L");
        assert_eq!(
            custom.typ_description.as_deref(),
            Some("CUSTOM BUILDER MYPLANE-1")
        );
    }
}
