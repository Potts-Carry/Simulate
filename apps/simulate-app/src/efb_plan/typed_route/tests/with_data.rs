//! Typed route text with the published navigation data: while it is on its way, when it is here,
//! when its cycle has ended, and when there is none.

use flightdeck_map::published_navdata::{PublishedEdition, RouteNavdata};
use flightdeck_map::rfc3339::parse_rfc3339_unix_s;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{catalog, labels};
use crate::efb_plan::route_data::{Progress, RouteData};
use crate::efb_plan::typed_route::{TypedRoute, read_typed_route};
use crate::efb_plan::{EfbPlanAction, EfbWorkspace};

#[path = "../../../../../../flightdeck/crates/flightdeck-map/src/route_reading/tests/packs.rs"]
mod packs;

const LOADING: &str = "Loading the navigation data. The route is read when it is here.";

fn published(until: &str, bytes: &[u8]) -> Value {
    let digest = Sha256::digest(bytes);
    json!({"current": {
        "effective_date": "2020-01-01",
        "airac_code": "2613",
        "effective_from_utc": "2020-01-01T00:00:00Z",
        "effective_until_utc": until,
        "size_bytes": bytes.len(),
        "sha256_hex": digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
        "site_path": "cycles/data.bin",
    }})
}

/// The data of a cycle that ends at `until`, as it is after a download.
fn navdata(until: &str, has_procedures: bool) -> RouteNavdata {
    let (points, procedures) = (packs::points_pack(), packs::procedures_pack());
    let mut index = json!({"schema_version": 4, "editions": {
        "faa_nasr_waypoints": published(until, &points),
    }});
    if has_procedures {
        index["editions"]["faa_cifp"] = published(until, &procedures);
    }
    let during = parse_rfc3339_unix_s("2020-06-01T00:00:00Z").unwrap() as f64;
    let edition = PublishedEdition::in_force(index.to_string().as_bytes(), during).unwrap();
    let points = edition.points.check(points).unwrap();
    let procedures = edition.procedures.map(|file| file.check(procedures));
    RouteNavdata::open(&points, procedures.transpose().unwrap()).unwrap()
}

/// Data whose download ended with `loaded`.
fn data(loaded: Result<RouteNavdata, String>) -> RouteData {
    let data = RouteData::default();
    assert!(data.begin(0.0));
    data.end(loaded);
    data
}

const IN_FORCE: &str = "2100-01-01T00:00:00Z";
const ENDED: &str = "2021-01-01T00:00:00Z";

fn typed(text: &str, data: &RouteData) -> TypedRoute {
    read_typed_route(text, &[], 0, &catalog(), data, &mut 1)
}

#[test]
fn airways_and_procedures_become_their_points() {
    let data = data(Ok(navdata(IN_FORCE, true)));
    let route = typed("KQQA GOING2 SBJ V3 MXE V29 ENO INTO4 KQQB", &data);
    assert_eq!(
        labels(&route.tokens),
        "KQQA CLIMB GATE SBJ PTW MXE ENO ENTER 50F BASE KQQB"
    );
    assert_eq!(route.open_text, "");
    assert_eq!(
        route.status,
        "Added 10 fix(es). Expanded SID GOING2, V3 (2 fixes \u{2192} MXE), \
         V29 (1 fix \u{2192} ENO), STAR INTO4."
    );
    let sbj = &route.tokens[3];
    assert!((sbj.lat_deg - 40.6).abs() < 1e-5 && (sbj.lon_deg + 74.7).abs() < 1e-5);
    assert_eq!(route.tokens[7].altitude_ft, Some(5_000));
}

#[test]
fn a_point_without_a_position_is_named() {
    let route = typed("KQQA HOLED1 GATE", &data(Ok(navdata(IN_FORCE, true))));
    assert_eq!(labels(&route.tokens), "KQQA CLIMB GATE");
    assert!(route.status.contains("LOST"), "{}", route.status);
}

#[test]
fn the_places_of_the_simulator_come_before_the_data() {
    let data = data(Ok(navdata(IN_FORCE, true)));
    let route = typed("EFHF/18 KREML@1500 47N/07 ENO ZMRS/33", &data);
    assert_eq!(
        labels(&route.tokens),
        "EFHF/18 KREML 15F 47N/07 ENO ZMRS/33"
    );
    assert_eq!(route.tokens[1].altitude_ft, Some(1_500));
    // The simulator has a point of this name, a few miles from the one in this data.
    let own = typed("ENO", &RouteData::default());
    assert_eq!(
        (route.tokens[3].lat_deg, route.tokens[3].lon_deg),
        (own.tokens[0].lat_deg, own.tokens[0].lon_deg)
    );
}

#[test]
fn a_departure_belongs_to_an_airport_that_the_simulator_knows() {
    let data = data(Ok(navdata(IN_FORCE, true)));
    let route = typed("KTEB LEAVE1 SBJ", &data);
    assert!(
        crate::efb_plan::tokens::aerodrome(&catalog(), "KTEB").is_some(),
        "the simulator has this airport itself"
    );
    assert_eq!(labels(&route.tokens), "KTEB/01 GATE SBJ");
    assert_eq!(route.status, "Added 3 fix(es). Expanded SID LEAVE1.");
}

#[test]
fn what_does_not_fit_is_explained_in_the_words_of_the_efb() {
    let route = typed("ENO V3 XYZZY", &data(Ok(navdata(IN_FORCE, true))));
    assert_eq!(route.open_text, "V3 XYZZY");
    let words = ["V3".to_owned(), "XYZZY".to_owned()];
    let explained = flightdeck_map::flight_plan::describe_unresolved_words(&words);
    assert_eq!(route.status, format!("Added 1 fix(es). {explained}"));
}

#[test]
fn text_that_needs_the_data_waits_for_it_as_a_whole() {
    let data = RouteData::default();
    assert!(data.begin(0.0));
    assert!(!data.begin(0.0), "one download at a time");
    // The simulator has the points of the first text itself.
    assert_eq!(
        labels(&typed("EFHF/18 KREML", &data).tokens),
        "EFHF/18 KREML"
    );

    let route = typed(" KREML V3 MXE ", &data);
    assert_eq!((route.tokens.len(), route.last_new), (0, None));
    assert_eq!(route.open_text, "KREML V3 MXE");
    assert_eq!(route.status, LOADING);
    assert!(!data.takes_waiting("KREML V3 MXE"), "it is not here yet");

    data.end(Ok(navdata(IN_FORCE, true)));
    assert!(data.takes_waiting("KREML V3 MXE"));
    assert!(!data.takes_waiting("KREML V3 MXE"), "it is read once");
}

#[test]
fn text_that_was_changed_does_not_wait_any_more() {
    let data = RouteData::default();
    assert!(data.begin(0.0));
    assert_eq!(typed("SBJ V3 MXE", &data).status, LOADING);
    data.end(Ok(navdata(IN_FORCE, true)));
    assert!(!data.takes_waiting("SBJ V3 M"));
    assert!(!data.takes_waiting("SBJ V3 MXE"));
}

#[test]
fn without_the_data_no_word_goes_to_another_place_of_that_name() {
    // `MXE` is a navaid, and `KMXE` is an airport in another state.
    let missing = data(Err("no answer".to_owned()));
    let route = typed("KREML V3 MXE", &missing);
    assert_eq!(labels(&route.tokens), "KREML");
    assert_eq!(route.open_text, "V3 MXE");
    assert_eq!(
        route.status,
        "Added 1 fix(es). Not found: V3, MXE. There is no navigation data: no answer."
    );
    assert!(missing.begin(0.0), "it can be tried again");

    let ended = data(Ok(navdata(ENDED, true)));
    let route = typed("SBJ V3 MXE", &ended);
    assert_eq!(route.tokens.len(), 0);
    assert_eq!(
        route.status,
        "Not found: SBJ, V3, MXE. The navigation data has expired."
    );
    let now = crate::sky_rig::wall_clock_utc_s();
    assert!(ended.begin(now), "the next cycle is wanted");
}

#[test]
fn a_cycle_without_procedures_says_so_when_a_word_is_left() {
    let data = data(Ok(navdata(IN_FORCE, false)));
    assert_eq!(typed("SBJ MXE", &data).status, "Added 2 fix(es).");
    let route = typed("SBJ V3 MXE", &data);
    assert_eq!(labels(&route.tokens), "SBJ MXE");
    assert_eq!(
        route.status,
        "Added 2 fix(es). Not found: V3. Airways and procedures of this cycle are not published yet."
    );
}

#[test]
fn the_tablet_reads_the_waiting_text_when_the_download_ends() {
    let catalog = catalog();
    let mut tablet = EfbWorkspace {
        omni_query: "SBJ V3 MXE".to_owned(),
        ..EfbWorkspace::default()
    };
    assert!(tablet.route_data.begin(0.0));
    assert!(!tablet.submit_omni_tokens(&catalog));
    assert_eq!(tablet.status_banner, LOADING.to_ascii_uppercase());
    assert_eq!(tablet.omni_query, "SBJ V3 MXE");
    assert!(!tablet.submit_waiting_text(&catalog));

    // The page keeps a copy of the handle until the download ends.
    let download = tablet.route_data.clone();
    download.end(Ok(navdata(IN_FORCE, true)));
    assert!(tablet.submit_waiting_text(&catalog));
    assert_eq!(labels(&tablet.tokens), "SBJ PTW MXE");
    assert_eq!(tablet.omni_query, "");
    assert!(!tablet.submit_waiting_text(&catalog));
}

#[test]
fn a_desktop_has_no_source_and_keeps_reading_what_it_knows() {
    let (mut catalog, surface) = (catalog(), crate::world_surface::WorldSurfaceHandle::new());
    let mut tablet = EfbWorkspace::default();
    let _ = tablet.apply_action(
        EfbPlanAction::FocusOmni(true),
        [0.0, 0.0],
        &mut catalog,
        &surface,
    );
    assert_eq!(tablet.route_data.progress(), Progress::NotAsked);
    assert_eq!(
        typed("SBJ V3 XYZZY", &tablet.route_data)
            .status
            .matches("navigation data")
            .count(),
        0
    );
}
