use std::collections::BTreeSet;

use great_circle::{LatLon, METRES_PER_NM, Sphere};

use super::*;

const KEWR: [f64; 2] = [40.6925, -74.1687];
const KBOS: [f64; 2] = [42.3629, -71.0064];
const NOW_S: f64 = 1_798_000_000.0;

fn file(key: &str, product: Product, bytes: u64, area: [f64; 4], states: &[&str]) -> PublishedFile {
    PublishedFile {
        key: key.to_owned(),
        product,
        bytes,
        boxes: vec![area.into()],
        states: states.iter().map(|state| (*state).to_owned()).collect(),
        installed: false,
        came_with_area: false,
    }
}

fn published() -> Vec<PublishedFile> {
    vec![
        file(
            "new-york",
            Product::VfrCharts,
            60,
            [-77.3, 39.8, -68.8, 44.3],
            &[],
        ),
        file(
            "los-angeles",
            Product::VfrCharts,
            50,
            [-121.7, 31.9, -114.9, 36.3],
            &[],
        ),
        file(
            "dtpp/ne-2",
            Product::Plates,
            132,
            [-79.8, 38.9, -71.8, 45.1],
            &["NJ", "NY"],
        ),
        file(
            "dtpp/ne-4",
            Product::Plates,
            92,
            [-82.7, 37.2, -74.7, 42.3],
            &["PA", "WV"],
        ),
        file(
            "terrain/east",
            Product::Terrain,
            1_178,
            [-90.0, 40.98, -67.5, 55.8],
            &[],
        ),
    ]
}

fn area(id: &str, place: Place, until_s: Option<f64>) -> AreaChoice {
    AreaChoice {
        id: id.to_owned(),
        place,
        until_s,
    }
}

fn named(id: &str) -> AreaChoice {
    let place = Place::Named {
        area: id.to_owned(),
    };
    area(id, place, None)
}

fn route(until_s: Option<f64>) -> AreaChoice {
    let place = Place::Route {
        places: vec![KEWR, KBOS],
        airports: vec![KEWR, KBOS],
    };
    area("flight", place, until_s)
}

fn choice(products: &[Product], areas: Vec<AreaChoice>) -> OfflineChoice {
    OfflineChoice {
        products: products.iter().copied().collect(),
        areas,
        kept: BTreeSet::new(),
    }
}

fn keys(plan: &OfflinePlan) -> Vec<&str> {
    plan.files.iter().map(|file| file.key.as_str()).collect()
}

/// Puts a file on the device as an area does.
fn bring(file: &mut PublishedFile) {
    file.installed = true;
    file.came_with_area = true;
}

#[test]
fn products_and_areas_together_decide_the_files() {
    let plan = plan_offline(
        &choice(&[Product::VfrCharts, Product::Plates], vec![named("us-nj")]),
        &published(),
        NOW_S,
    );
    assert_eq!(
        keys(&plan),
        ["new-york", "dtpp/ne-2"],
        "the box of ne-4 reaches into New Jersey"
    );
    assert_eq!((plan.bytes, plan.missing_bytes), (192, 192));
}

#[test]
fn what_is_on_the_device_is_not_counted_as_missing() {
    let mut files = published();
    bring(&mut files[0]);
    let plan = plan_offline(
        &choice(&[Product::VfrCharts, Product::Plates], vec![named("us-nj")]),
        &files,
        NOW_S,
    );
    assert_eq!((plan.bytes, plan.missing_bytes), (192, 132));
    assert_eq!(plan.areas[0].missing_bytes, 132);
}

#[test]
fn a_file_two_areas_want_counts_once_and_outlives_one_of_them() {
    let mut files = published();
    bring(&mut files[0]);
    let both = choice(
        &[Product::VfrCharts],
        vec![named("us-ny"), route(Some(NOW_S - 1.0))],
    );
    let plan = plan_offline(&both, &files, NOW_S - 2.0);
    assert_eq!(plan.bytes, 60);
    assert_eq!(plan.files[0].areas, ["us-ny", "flight"]);
    let later = plan_offline(&both, &files, NOW_S);
    assert!(later.areas[1].ended);
    assert_eq!(later.files[0].areas, ["us-ny"]);
    assert_eq!(later.unneeded, [""; 0]);
}

#[test]
fn a_flight_that_is_over_gives_its_files_free() {
    let mut files = published();
    bring(&mut files[0]);
    let plan = plan_offline(
        &choice(&[Product::VfrCharts], vec![route(Some(NOW_S - 1.0))]),
        &files,
        NOW_S,
    );
    assert_eq!(keys(&plan), [""; 0]);
    assert_eq!(plan.unneeded, ["new-york"]);
}

#[test]
fn only_what_came_with_an_area_and_says_where_it_is_can_be_unneeded() {
    let over = choice(&[Product::VfrCharts], vec![route(Some(NOW_S - 1.0))]);
    let mut files = published();
    files[0].installed = true;
    assert_eq!(plan_offline(&over, &files, NOW_S).unneeded, [""; 0]);
    bring(&mut files[0]);
    files[0].boxes = vec![[0.0; 4].into()];
    assert_eq!(plan_offline(&over, &files, NOW_S).unneeded, [""; 0]);
    files[0].boxes.clear();
    assert_eq!(plan_offline(&over, &files, NOW_S).unneeded, [""; 0]);
}

#[test]
fn a_file_chosen_by_itself_stays_without_an_area() {
    let mut files = published();
    bring(&mut files[1]);
    let mut chosen = choice(&[Product::VfrCharts], vec![named("us-nj")]);
    chosen.kept.insert("los-angeles".to_owned());
    let plan = plan_offline(&chosen, &files, NOW_S);
    assert_eq!(keys(&plan), ["new-york", "los-angeles"]);
    assert_eq!(plan.files[1].areas, [""; 0]);
    assert_eq!(plan.unneeded, [""; 0]);
}

#[test]
fn nothing_is_called_unneeded_while_an_area_cannot_be_read() {
    let mut files = published();
    bring(&mut files[0]);
    let plan = plan_offline(
        &choice(&[Product::VfrCharts], vec![named("mars-olympus")]),
        &files,
        NOW_S,
    );
    assert!(!plan.areas[0].known);
    assert_eq!(plan.unneeded, [""; 0]);
}

#[test]
fn a_product_nobody_publishes_there_is_reported_without_files() {
    let plan = plan_offline(
        &choice(&[Product::VfrCharts], vec![named("eu-de")]),
        &published(),
        NOW_S,
    );
    assert_eq!(plan.areas[0].products[0].keys, [""; 0]);
    assert!(plan.areas[0].known);
}

#[test]
fn terrain_is_cut_so_the_size_of_its_file_does_not_count() {
    let plan = plan_offline(
        &choice(&[Product::Terrain], vec![route(None)]),
        &published(),
        NOW_S,
    );
    assert_eq!(keys(&plan), ["terrain/east"]);
    assert_eq!((plan.bytes, plan.areas[0].bytes), (0, 0));
}

#[test]
fn terrain_chosen_by_itself_is_kept_whole_also_where_an_area_takes_a_part() {
    let mut chosen = choice(&[Product::Terrain], vec![named("us-nj")]);
    let key = {
        let plan = plan_offline(&chosen, &published(), 0.0);
        assert!(plan.files.iter().all(|file| !file.whole));
        plan.files[0].key.clone()
    };
    chosen.kept.insert(key.clone());
    let plan = plan_offline(&chosen, &published(), 0.0);
    let file = plan.files.iter().find(|file| file.key == key).unwrap();
    assert!(file.whole && !file.areas.is_empty());
    let size = published()
        .iter()
        .find(|file| file.key == key)
        .unwrap()
        .bytes;
    assert_eq!((plan.bytes, plan.missing_bytes), (size, size));
}

#[test]
fn an_older_edition_that_came_with_an_area_goes_with_it() {
    let mut files = published();
    files[0].came_with_area = true;
    assert_eq!(
        plan_offline(&choice(&[Product::VfrCharts], vec![]), &files, 0.0).unneeded,
        ["new-york"]
    );
}

#[test]
fn a_corridor_reaches_as_far_as_it_says_and_no_farther() {
    let (from, to) = (LatLon::new(40.0, -100.0), LatLon::new(40.0, -80.0));
    let reach = Reach::along(&[from, to], &[]);
    let halfway = great_circle::Arc::between(from, to);
    let middle = halfway.at(halfway.length_rad() / 2.0);
    let course = middle.initial_bearing_deg(to);
    let touches_at = |side_nm: f64| {
        let place = Sphere::EARTH.destination(middle, course + 90.0, side_nm * METRES_PER_NM);
        reach.touches(&AreaBox {
            west: place.lon_deg - 1e-4,
            south: place.lat_deg - 1e-4,
            east: place.lon_deg + 1e-4,
            north: place.lat_deg + 1e-4,
        })
    };
    assert!(touches_at(ROUTE_SIDE_NM - 0.1));
    assert!(!touches_at(ROUTE_SIDE_NM + 0.3));
}

#[test]
fn boxes_meet_across_the_antimeridian() {
    let aleutians = AreaBox::from([172.3, 51.1, -129.9, 71.5]);
    assert!(aleutians.overlaps(&AreaBox::from([-180.0, 50.0, -170.0, 55.0])));
    assert!(aleutians.overlaps(&AreaBox::from([170.0, 50.0, 175.0, 55.0])));
    assert!(!aleutians.overlaps(&AreaBox::from([5.8, 47.2, 15.1, 55.1])));
    let fiji = Reach::around(LatLon::new(-17.8, 179.5), 100.0);
    assert!(fiji.touches(&AreaBox::from([-180.0, -19.0, -179.0, -17.0])));
}

#[test]
fn areas_are_found_by_name_and_by_code() {
    let titles = |text| -> Vec<_> {
        find_areas(text)
            .into_iter()
            .map(|area| area.title)
            .collect()
    };
    assert_eq!(titles("new j"), ["New Jersey"]);
    assert_eq!(titles("jersey"), ["New Jersey"]);
    assert_eq!(titles("nj"), ["New Jersey"]);
    assert_eq!(titles("germany"), ["Germany"]);
    assert_eq!(titles("northeast"), ["US Northeast"]);
    assert_eq!(titles("  "), titles(""));
}

#[test]
fn every_named_area_is_usable_and_named_once() {
    let areas = find_areas("");
    let ids: BTreeSet<_> = areas.iter().map(|area| area.id.as_str()).collect();
    assert_eq!(ids.len(), areas.len());
    for area in &areas {
        assert!(
            !area.boxes.is_empty() && area.boxes.iter().all(AreaBox::is_usable),
            "{}",
            area.id
        );
        assert_eq!(named_area(&area.id).as_ref(), Some(area));
    }
    let whole = named_area("us").map(|area| area.states).unwrap_or_default();
    for region in areas
        .iter()
        .filter(|area| area.title.starts_with("US ") && area.states.len() > 1)
    {
        assert!(
            region.states.iter().all(|state| whole.contains(state)),
            "{}",
            region.id
        );
    }
}
