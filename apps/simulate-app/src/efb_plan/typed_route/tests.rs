//! Route text typed on the tablet and on the page.

use super::{TypedRoute, read_typed_route};
use crate::efb_plan::{ChipBadge, EfbPlanAction, EfbWorkspace, RouteData, RouteToken};
use crate::esc_menu::HubCatalog;
use crate::world_surface::WorldSurfaceHandle;

mod with_data;

fn catalog() -> HubCatalog {
    let mut catalog = HubCatalog::with_global_airports();
    catalog.seed_ad_hoc_presets(&WorldSurfaceHandle::new());
    catalog
}

fn labels(tokens: &[RouteToken]) -> String {
    let labels: Vec<String> = tokens.iter().map(RouteToken::chip_label).collect();
    labels.join(" ")
}

/// Types `text` into the route `before`, behind its first `place` chips.
fn typed_into(before: &str, place: usize, text: &str) -> TypedRoute {
    let (catalog, data, mut next_id) = (catalog(), RouteData::default(), 1);
    let before = read_typed_route(before, &[], 0, &catalog, &data, &mut next_id);
    assert_eq!(before.open_text, "");
    let typed = read_typed_route(text, &before.tokens, place, &catalog, &data, &mut next_id);
    let mut ids: Vec<u32> = typed.tokens.iter().map(|token| token.id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), typed.tokens.len(), "every chip has its own id");
    typed
}

#[test]
fn words_that_name_no_point_stay_in_the_field_and_are_told() {
    for (text, chips, open_text, status) in [
        (
            "efhf/18 kohtl xyzzy kreml zmrs/33",
            "EFHF/18 KOHTL KREML ZMRS/33",
            "XYZZY",
            "Added 4 fix(es). Not found: XYZZY.",
        ),
        ("nope", "", "NOPE", "Not found: NOPE."),
        (
            "EFHF/99 KREML",
            "KREML",
            "EFHF/99",
            "Added 1 fix(es). No such runway: EFHF/99.",
        ),
        ("KREML DCT EFHF/18", "KREML EFHF/18", "", "Added 2 fix(es)."),
        (
            "ENO/N0150A095 SIE",
            "ENO SIE",
            "",
            "Added 2 fix(es). Not simulated: N0150A095.",
        ),
    ] {
        let typed = typed_into("", 0, text);
        assert_eq!(labels(&typed.tokens), chips, "{text}");
        assert_eq!(typed.open_text, open_text, "{text}");
        assert_eq!(typed.status, status, "{text}");
    }
}

#[test]
fn the_page_reads_the_forms_that_the_tablet_of_the_pilot_reads() {
    // The code of the airline, positions as ICAO writes them, a position in degrees, and altitudes.
    let typed = typed_into(
        "",
        0,
        "EWR 4030N07415W 55.749,37.625 LAKE:55.8/37.6 KREML@1500",
    );
    assert_eq!(typed.open_text, "");
    let seen: Vec<(String, ChipBadge)> = typed
        .tokens
        .iter()
        .map(|token| (token.ident(), token.badge()))
        .collect();
    let seen: Vec<(&str, ChipBadge)> = seen
        .iter()
        .map(|(name, badge)| (name.as_str(), *badge))
        .collect();
    assert_eq!(
        seen,
        [
            ("KEWR", ChipBadge::Airport),
            ("4030N07415W", ChipBadge::MapPin),
            ("55.75N/37.62E", ChipBadge::MapPin),
            ("LAKE", ChipBadge::Waypoint),
            ("KREML", ChipBadge::Waypoint),
        ]
    );
    let place = |at: usize| {
        let token: &RouteToken = &typed.tokens[at];
        (token.lat_deg, token.lon_deg, token.altitude_ft)
    };
    assert_eq!(place(1), (40.5, -74.25, None));
    assert_eq!(place(2), (55.749, 37.625, None));
    assert_eq!(place(3), (55.8, 37.6, None));
    assert_eq!(place(4).2, Some(1_500));
}

#[test]
fn a_runway_goes_to_the_chip_of_its_word() {
    for (before, place, text, chips) in [
        (
            "",
            0,
            "KDOV/01 ENO 47N/07 KEWR/22L",
            "KDOV/01 ENO 47N/07 KEWR/22L",
        ),
        ("", 0, "EFHF KREML EFHF/36", "EFHF/18 KREML EFHF/36"),
        // The reader does not repeat a point that the route has just reached or goes to next.
        (
            "EFHF/18 ZMRS/15",
            1,
            "EFHF/36 KREML",
            "EFHF/36 KREML ZMRS/15",
        ),
        (
            "EFHF/18 ZMRS/15",
            1,
            "KREML ZMRS/33",
            "EFHF/18 KREML ZMRS/33",
        ),
        (
            "EFHF/18 ZMRS/15",
            1,
            "KREML EFHF/36",
            "EFHF/18 KREML EFHF/36 ZMRS/15",
        ),
    ] {
        let typed = typed_into(before, place, text);
        assert_eq!(labels(&typed.tokens), chips, "{before} + {text}");
        assert_eq!(typed.open_text, "", "{text}");
    }
    let twice = typed_into("", 0, "EFHF/18 EFHF/36");
    assert_eq!(labels(&twice.tokens), "EFHF/18");
    assert_eq!(twice.status, "Added 1 fix(es). Typed twice: EFHF/36.");
}

#[test]
fn chips_that_were_there_keep_what_they_have() {
    let (catalog, data) = (catalog(), RouteData::default());
    let mut next_id = 1;
    let mut before = read_typed_route(
        "EFHF/18 KREML@1500 ZMRS/33",
        &[],
        0,
        &catalog,
        &data,
        &mut next_id,
    );
    before.tokens[1].fly_over = true;
    let typed = read_typed_route("KOHTL", &before.tokens, 1, &catalog, &data, &mut next_id);
    assert_eq!(typed.last_new, Some(1));
    assert_eq!(labels(&typed.tokens), "EFHF/18 KOHTL KREML 15F ZMRS/33");
    let kept: Vec<&RouteToken> = typed
        .tokens
        .iter()
        .filter(|token| token.ident() != "KOHTL")
        .collect();
    assert_eq!(kept, before.tokens.iter().collect::<Vec<_>>());

    let again = read_typed_route("KREML", &before.tokens, 2, &catalog, &data, &mut next_id);
    assert_eq!((again.tokens, again.last_new), (before.tokens, None));
    assert_eq!(again.status, "The route has this point already.");
}

#[test]
fn the_tablet_keeps_the_words_that_it_could_not_read() {
    let (mut catalog, surface) = (catalog(), WorldSurfaceHandle::new());
    let mut tablet = EfbWorkspace {
        omni_query: "EFHF XYZZY ZMRS".to_owned(),
        ..EfbWorkspace::default()
    };
    assert!(tablet.submit_omni_tokens(&catalog));
    assert_eq!(tablet.omni_query, "XYZZY");
    assert_eq!(tablet.status_banner, "ADDED 2 FIX(ES). NOT FOUND: XYZZY.");
    assert!(!tablet.submit_omni_tokens(&catalog));
    assert_eq!(labels(&tablet.tokens), "EFHF/18 ZMRS/33");

    // A suggestion completes the last word, and the words before it are read, too.
    tablet.selected_chip = Some(0);
    tablet.omni_query = "KOHTL KREM".to_owned();
    let effect = EfbPlanAction::PickSuggestion(0);
    let _ = tablet.apply_action(effect, [55.7, 37.6], &mut catalog, &surface);
    assert_eq!(labels(&tablet.tokens), "EFHF/18 KOHTL KREML ZMRS/33");
    assert_eq!(tablet.omni_query, "");
}
