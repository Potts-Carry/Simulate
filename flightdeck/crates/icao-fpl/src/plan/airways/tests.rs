//! Joining a filed route at a point it names, and at one that lies on its airway.

use super::{continue_as_filed, no_airways, route_from, route_to, spelled_out};
use crate::plan::test_records::v29;

fn words(route: &str) -> Vec<String> {
    route.split_whitespace().map(str::to_owned).collect()
}

fn joined(route: &str, filed: &str) -> String {
    let mut route = words(route);
    continue_as_filed(&mut route, &words(filed), &v29);
    route.join(" ")
}

#[test]
fn the_filed_route_goes_on_from_where_the_new_words_meet_it() {
    let filed = "SKORR4 SWANN DCT ENO V29 DQO/N0120A060 V157 ARD";
    for (route, expected) in [
        ("", filed),
        ("DCT", filed),
        ("PORTT4 ENO", "PORTT4 ENO V29 DQO/N0120A060 V157 ARD"),
        ("PORTT4 BLARE", "PORTT4 BLARE V29 DQO/N0120A060 V157 ARD"),
        ("DCT DQO", "DCT DQO/N0120A060 V157 ARD"),
        ("PORTT4", "PORTT4 SWANN DCT ENO V29 DQO/N0120A060 V157 ARD"),
        (
            "DCT SBY",
            "DCT SBY SWANN DCT ENO V29 DQO/N0120A060 V157 ARD",
        ),
        ("SKORR4", filed),
    ] {
        assert_eq!(joined(route, filed), expected, "{route}");
    }
}

#[test]
fn a_departure_named_as_outside_the_united_states_replaces_the_filed_one() {
    assert_eq!(
        joined("LEK2B", "BCN1G SWANN DCT ENO V29 DQO"),
        "LEK2B SWANN DCT ENO V29 DQO"
    );
}

#[test]
fn without_airway_data_only_named_points_join() {
    let mut route = words("PORTT4 BLARE");
    continue_as_filed(&mut route, &words("ENO V29 DQO"), &no_airways);
    assert_eq!(route.join(" "), "PORTT4 BLARE ENO V29 DQO");
}

#[test]
fn a_route_is_cut_at_a_point_on_its_airway() {
    let filed = words("SWANN ENO V29 DQO ARD");
    let cut = |point| {
        [
            route_from(&filed, point, &v29).unwrap().join(" "),
            route_to(&filed, point, &v29).unwrap().join(" "),
        ]
    };
    assert_eq!(cut("BLARE"), ["BLARE V29 DQO ARD", "SWANN ENO V29 BLARE"]);
    assert_eq!(cut("DQO"), ["DQO ARD", "SWANN ENO V29 DQO"]);
    assert_eq!(route_from(&filed, "SBY", &v29), None);
}

#[test]
fn an_airway_and_its_points_are_the_same_way() {
    let spelled = |route| spelled_out(&words(route), &v29).join(" ");
    assert_eq!(spelled("ENO V29 DQO ARD"), "ENO BLARE SMYRA DQO ARD");
    assert_eq!(
        spelled("ENO V29 SMYRA V29 DQO ARD"),
        spelled("ENO V29 DQO ARD")
    );
    assert_eq!(spelled("ENO V16 DQO"), "ENO V16 DQO");
    assert_eq!(spelled("ENO"), "ENO");
}
