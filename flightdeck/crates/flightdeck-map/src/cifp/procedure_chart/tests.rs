//! Charts and procedures as the FAA lists them for the same airport.

use super::{ChartListing, CodedProcedure, chart_of_procedure, procedure_of_chart};

const SID: u8 = 0;
const STAR: u8 = 1;
const APPROACH: u8 = 2;

fn chart(kind: Option<u8>, title: &str, coded_ident: &str) -> ChartListing {
    ChartListing {
        kind,
        title: title.to_owned(),
        coded_ident: coded_ident.to_owned(),
    }
}

fn procedure(kind: u8, ident: &str) -> CodedProcedure {
    CodedProcedure {
        kind,
        ident: ident.to_owned(),
    }
}

fn charts() -> Vec<ChartListing> {
    vec![
        chart(None, "AIRPORT DIAGRAM", ""),
        chart(Some(APPROACH), "ILS RWY 04R (CAT II - III)", ""),
        chart(Some(APPROACH), "ILS OR LOC RWY 04L", ""),
        chart(Some(APPROACH), "ILS OR LOC RWY 04R", ""),
        chart(Some(APPROACH), "ILS Y OR LOC Y RWY 23", ""),
        chart(Some(APPROACH), "ILS Z OR LOC Z RWY 23", ""),
        chart(Some(APPROACH), "RNAV (GPS) Z RWY 23", ""),
        chart(Some(APPROACH), "RNAV (RNP) Y RWY 23", ""),
        chart(Some(APPROACH), "RNAV (GPS) RWY 05", ""),
        chart(Some(APPROACH), "VOR RWY 13L/R", ""),
        chart(Some(APPROACH), "VOR/DME-A", ""),
        chart(Some(APPROACH), "RNAV (GPS)-A", ""),
        chart(Some(SID), "BLZZR SIX (RNAV), CONT.1", "BLZZR6.BLZZR"),
        chart(Some(SID), "BLZZR SIX (RNAV)", "BLZZR6.BLZZR"),
        chart(Some(STAR), "CAMRN FIVE", "CAMRN.CAMRN5"),
    ]
}

fn title_for(kind: u8, ident: &str) -> Option<String> {
    let charts = charts();
    chart_of_procedure(&procedure(kind, ident), &charts)
        .and_then(|index| charts.get(index))
        .map(|chart| chart.title.clone())
}

#[test]
fn an_approach_finds_its_chart_by_the_title() {
    for (ident, title) in [
        ("I04L", "ILS OR LOC RWY 04L"),
        ("L04L", "ILS OR LOC RWY 04L"),
        ("I04R", "ILS OR LOC RWY 04R"),
        ("I23-Y", "ILS Y OR LOC Y RWY 23"),
        ("L23-Z", "ILS Z OR LOC Z RWY 23"),
        ("R23-Z", "RNAV (GPS) Z RWY 23"),
        ("H23-Y", "RNAV (RNP) Y RWY 23"),
        ("R05", "RNAV (GPS) RWY 05"),
        ("S13L", "VOR RWY 13L/R"),
        ("D13R", "VOR RWY 13L/R"),
        ("VDM-A", "VOR/DME-A"),
        ("RNV-A", "RNAV (GPS)-A"),
    ] {
        assert_eq!(
            title_for(APPROACH, ident).as_deref(),
            Some(title),
            "{ident}"
        );
    }
}

#[test]
fn a_departure_and_an_arrival_find_their_chart_by_the_code() {
    assert_eq!(
        title_for(SID, "BLZZR6").as_deref(),
        Some("BLZZR SIX (RNAV)")
    );
    assert_eq!(title_for(STAR, "CAMRN5").as_deref(), Some("CAMRN FIVE"));
}

#[test]
fn no_chart_is_better_than_that_of_another_procedure() {
    for (kind, ident) in [
        (APPROACH, "I13L"),
        (APPROACH, "R04L"),
        (APPROACH, "I23"),
        (APPROACH, "R23-X"),
        (APPROACH, "L05"),
        (APPROACH, "VDM-B"),
        (SID, "BLZZR7"),
        (STAR, "BLZZR6"),
        (SID, ""),
    ] {
        assert_eq!(title_for(kind, ident), None, "{ident}");
    }
}

#[test]
fn a_chart_finds_the_first_procedure_of_its_title() {
    let procedures = ["L04L", "I04L", "R04LY", "VDM-A"].map(|ident| procedure(APPROACH, ident));
    let shown = |title: &str| {
        procedure_of_chart(&chart(Some(APPROACH), title, ""), &procedures)
            .and_then(|index| procedures.get(index))
            .map(|procedure| procedure.ident.as_str())
    };
    assert_eq!(shown("ILS OR LOC RWY 04L"), Some("I04L"));
    assert_eq!(shown("RNAV (GPS) Y RWY 04L"), Some("R04LY"));
    assert_eq!(shown("VOR/DME-A"), Some("VDM-A"));
    assert_eq!(shown("ILS OR LOC RWY 22L"), None);
    assert_eq!(
        procedure_of_chart(&chart(None, "AIRPORT DIAGRAM", ""), &procedures),
        None
    );
}
