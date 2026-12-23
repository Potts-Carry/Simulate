use super::{decode_notam_report, notice_words, weather_words};

#[test]
fn a_notice_is_told_without_its_number_and_with_its_times_in_words() {
    let report = decode_notam_report("!EWR 12/069 EWR RWY 11/29 CLSD 2612230400-2612232200");
    assert_eq!(
        report.decoded_text,
        "Runway 11/29 closed. In effect from 23 Dec 04:00Z until 23 Dec 22:00Z."
    );
    assert_eq!(report.fields[0].label, "Effective");
    assert_eq!(
        report.fields[0].value,
        "from 23 Dec 04:00Z until 23 Dec 22:00Z"
    );
}

#[test]
fn a_notice_without_an_end_or_with_an_estimated_end_says_so() {
    for (raw, expected) in [
        (
            "!SMQ 12/006 SMQ RWY 17/35 N 650FT CLSD 2612010000-PERM",
            "Runway 17/35 north 650 ft closed. In effect from 1 Dec 00:00Z until further notice.",
        ),
        (
            "!CDW 12/003 N51 RWY 22 PAPI U/S 2612200000-2701312359EST",
            "Runway 22 PAPI unserviceable. In effect from 20 Dec 00:00Z until 31 Jan 23:59Z (estimated).",
        ),
    ] {
        assert_eq!(decode_notam_report(raw).decoded_text, expected);
    }
}

#[test]
fn names_of_taxiways_stay_and_directions_become_words() {
    assert_eq!(
        notice_words("!EWR 12/071 EWR TWY B BTN TWY N AND TWY P CLSD 2612230400-2612240400"),
        "Taxiway B between taxiway N and taxiway P closed"
    );
    assert_eq!(
        notice_words(
            "!EWR 12/080 EWR OBST CRANE (1.9NM NW EWR) 268FT (250FT AGL) FLAGGED AND LGTD"
        ),
        "Obstruction crane (1.9 NM northwest EWR) 268 ft (250 ft AGL) flagged and lighted"
    );
    assert_eq!(notice_words("!TEB 12/001 TEB AD AP CLSD"), "Airport closed");
}

#[test]
fn a_state_and_a_country_are_not_taken_for_contractions() {
    assert_eq!(
        notice_words("!FDC 6/1234 MKE IAP GENERAL MITCHELL INTL, MILWAUKEE, WI. US CUSTOMS CLSD"),
        "IAP GENERAL MITCHELL INTL, MILWAUKEE, WI. US CUSTOMS closed"
    );
}

#[test]
fn text_that_only_looks_like_a_notice_is_kept() {
    assert_eq!(notice_words("NOTAM"), "NOTAM");
    assert_eq!(notice_words(""), "");
    assert_eq!(
        decode_notam_report("RWY 04L/22R CLSD 2613990400-2612232200").decoded_text,
        "Runway 04L/22R closed 2613990400-2612232200"
    );
}

#[test]
fn light_turbulence_is_not_lighting() {
    assert_eq!(
        weather_words("LGT TO MOD TURB BLW 080"),
        "Light to moderate turbulence below 080"
    );
}
