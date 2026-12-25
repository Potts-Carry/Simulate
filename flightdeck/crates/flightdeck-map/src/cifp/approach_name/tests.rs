//! Coded names and chart titles of real approaches.

use super::{ApproachAid, ApproachEnd, ApproachName};

fn titled(code: &str) -> (String, String) {
    let name = ApproachName::from_code(code).unwrap_or_else(|| panic!("{code} is not read"));
    (name.title(), name.badge())
}

#[test]
fn a_code_reads_as_the_title_of_its_chart() {
    for (code, title, badge) in [
        ("I04L", "ILS RWY 04L", "ILS 04L"),
        ("R22", "RNAV (GPS) RWY 22", "RNAV 22"),
        ("R22-X", "RNAV (GPS) X RWY 22", "RNAV X 22"),
        ("R04LY", "RNAV (GPS) Y RWY 04L", "RNAV Y 04L"),
        ("H06-Z", "RNAV (RNP) Z RWY 06", "RNP Z 06"),
        ("B10", "LOC BC RWY 10", "LOC BC 10"),
        ("VOR-A", "VOR-A", "VOR-A"),
        ("VDM-B", "VOR/DME-B", "VOR/DME-B"),
        ("RNV-A", "RNAV (GPS)-A", "RNAV-A"),
        ("RNVA", "RNAV (GPS)-A", "RNAV-A"),
        ("LBC-B", "LOC BC-B", "LOC BC-B"),
        ("R027", "COPTER RNAV (GPS) 027", "COPTER RNAV 027"),
    ] {
        assert_eq!(titled(code), (title.to_owned(), badge.to_owned()), "{code}");
    }
}

#[test]
fn a_side_of_a_runway_is_not_a_variant() {
    let name = ApproachName::from_code("I04L");
    assert_eq!(
        name.map(|name| name.end),
        Some(ApproachEnd::Runway {
            designator: "04L".to_owned(),
            variant: None
        })
    );
}

#[test]
fn a_code_that_is_no_approach_is_not_read() {
    for code in [
        "", "I", "I4", "K22", "I22-", "I22-ZZ", "VOR-", "ABC-A", "Ü04",
    ] {
        assert_eq!(ApproachName::from_code(code), None, "{code}");
    }
}

#[test]
fn a_chart_names_every_approach_it_shows() {
    let name = |aid, designator: &str, variant| ApproachName {
        aid,
        end: ApproachEnd::Runway {
            designator: designator.to_owned(),
            variant,
        },
    };
    assert_eq!(
        ApproachName::from_chart_title("ILS Z OR LOC Z RWY 06"),
        vec![
            name(ApproachAid::Ils, "06", Some('Z')),
            name(ApproachAid::Localizer, "06", Some('Z')),
        ]
    );
    assert_eq!(
        ApproachName::from_chart_title("ILS or LOC/DME Y RWY 18 (CAT II)"),
        vec![
            name(ApproachAid::Ils, "18", Some('Y')),
            name(ApproachAid::Localizer, "18", Some('Y')),
        ]
    );
    for title in ["VOR RWY 13L/R", "VOR RWY 13L/13R"] {
        assert_eq!(
            ApproachName::from_chart_title(title),
            vec![
                name(ApproachAid::Vor, "13L", None),
                name(ApproachAid::Vor, "13R", None),
            ],
            "{title}"
        );
    }
    assert_eq!(
        ApproachName::from_chart_title("VOR OR GPS-A"),
        vec![
            ApproachName {
                aid: ApproachAid::Vor,
                end: ApproachEnd::Circling('A')
            },
            ApproachName {
                aid: ApproachAid::Gps,
                end: ApproachEnd::Circling('A')
            },
        ]
    );
}

#[test]
fn a_chart_of_other_approaches_names_none_of_these() {
    for title in [
        "AIRPORT DIAGRAM",
        "BLZZR SIX (RNAV)",
        "COPTER ILS OR LOC RWY 22",
        "ILS PRM RWY 22L (SIMULTANEOUS CLOSE PARALLEL)",
        "HI-TACAN RWY 05",
        "HI-ILS OR LOC RWY 18",
        "PARKWAY VISUAL RWY 13L/R",
    ] {
        assert_eq!(ApproachName::from_chart_title(title), Vec::new(), "{title}");
    }
}
