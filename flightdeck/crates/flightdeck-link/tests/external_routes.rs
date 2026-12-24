//! Routes that another app or a person hands to the panel bridge as text.

use flightdeck_link::panel_bridge::fpl_format::parse_external_flight_plan;

#[test]
fn a_quantity_is_left_out_and_a_fix_that_ends_like_one_stays() {
    let route = "KAAA CRAFT ROCKT NYMPH INFFT KBBB 115kts 10.5gph 5500ft";
    let idents: Vec<String> = parse_external_flight_plan(route)
        .into_iter()
        .map(|point| point.ident)
        .collect();
    assert_eq!(idents, ["KAAA", "CRAFT", "ROCKT", "NYMPH", "INFFT", "KBBB"]);
}
