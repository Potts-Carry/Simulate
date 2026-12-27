//! The status under the Mission Dock tells all it has room for, over nothing else, and
//! shows when it could not.

use flightdeck_ownship::RouteWaypoint;
use sim_maplibre::EfbDisplayMode;

use super::{DockFoot, LINE_H, TEXT, dock_foot};
use crate::cockpit_rig::efb_chrome::{EfbChrome, EfbHit, EfbLabel, EfbPlacement};
use crate::efb_plan::{EfbPlanAction, EfbTab, EfbWorkspace};
use crate::esc_menu::catalog::HubCatalog;
use crate::esc_menu::view::{ADVANCE_PER_SIZE, glyph_safe};
use crate::map_rig::{EfbCommand, EfbStatus};
use crate::world_surface::WorldSurfaceHandle;

const DOCK: [f32; 4] = [8.0, 8.0, 308.0, 633.6];
/// Drawn glyph height over cell height: the panel pack's glyphs overhang their cell.
const GLYPH_HEIGHT_PER_SIZE: f32 = 1.2;
const LANDSCAPE: [[u32; 2]; 4] = [[1280, 720], [2560, 1440], [800, 600], [874, 402]];
const PORTRAIT: [[u32; 2]; 2] = [[1080, 1920], [402, 874]];

fn place(ident: &str, at: Option<[f64; 2]>) -> RouteWaypoint {
    let [latitude_deg, longitude_deg] = at.unwrap_or_default();
    RouteWaypoint {
        ident: ident.to_owned(),
        latitude_deg,
        longitude_deg,
        has_coords: at.is_some(),
        altitude_constraint: None,
    }
}

/// A tablet after a panel sent a route of 14 known fixes and `unknown` others.
fn tablet_with_route(unknown: usize) -> EfbWorkspace {
    let known = (0..14).map(|i| {
        let at = [39.0 + f64::from(i) * 0.2, -75.0];
        place(&format!("TST{i:02}"), Some(at))
    });
    let missing = (0..unknown).map(|i| place(&format!("QZX{i:02}"), None));
    let route: Vec<RouteWaypoint> = known.chain(missing).collect();
    let mut tablet = EfbWorkspace::default();
    assert!(tablet.apply_panel_route(&route, &HubCatalog::with_global_airports(), false));
    assert_eq!(tablet.tokens.len(), 14);
    tablet
}

fn view(mode: EfbDisplayMode) -> EfbStatus {
    EfbStatus {
        mode,
        collapsed: false,
        zoom: 10.2,
        north_up: false,
        custom_bearing: false,
        free_pan: false,
        plate_shown: false,
        plate_opacity_pct: 75,
        diagram_shown: true,
        graphic_tfr: None,
        airport: "KEWR".to_owned(),
        plate_title: None,
        satellite: false,
    }
}

/// The chrome of a `size` window without and with what `tablet` puts on it.
fn laid_out(size: [u32; 2], mode: EfbDisplayMode, tablet: &EfbWorkspace) -> (EfbChrome, EfbChrome) {
    let bare = EfbChrome::new(size, &view(mode), EfbPlacement::default());
    let mut full = bare.clone();
    let catalog = HubCatalog::with_global_airports();
    full.attach_workspace(
        tablet,
        [39.0, -75.0],
        120.0,
        &catalog,
        &WorldSurfaceHandle::new(),
    );
    (bare, full)
}

fn label_box(label: &EfbLabel) -> [f32; 4] {
    let [x, y] = label.at;
    let w = label.text.chars().count() as f32 * label.size * ADVANCE_PER_SIZE;
    let h = label.size * GLYPH_HEIGHT_PER_SIZE;
    [x, y - h * 0.5, w, h]
}

fn overlap([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

/// The words of `status` as the panel's glyphs can show them: it has no brackets or commas.
fn drawn(status: &str) -> String {
    let safe = glyph_safe(status, usize::MAX);
    safe.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn told(labels: &[&EfbLabel]) -> String {
    let lines: Vec<&str> = labels.iter().map(|l| l.text.as_str()).collect();
    lines.join(" ")
}

/// Checks the status of `tablet` in a `size` window against the dock and everything else in
/// it, and returns what it says.
fn check_dock(size: [u32; 2], tablet: &EfbWorkspace) -> String {
    let (bare, full) = laid_out(size, EfbDisplayMode::ExpandedEfb, tablet);
    let [dock, panels @ ..] = full.panels.as_slice() else {
        panic!("{size:?} has no dock");
    };
    let (status, labels): (Vec<&EfbLabel>, Vec<&EfbLabel>) =
        full.labels.iter().partition(|l| l.size == TEXT);
    assert!(!status.is_empty(), "{size:?}");
    let [dx, dy, dw, dh] = dock.rect;
    let what = format!("{size:?} {:?}", tablet.tab);
    for line in &status {
        let at = label_box(line);
        let [x, y, w, h] = at;
        assert!(x >= dx && x + w <= dx + dw - 8.0, "{what} {}", line.text);
        assert!(y >= dy && y + h <= dy + dh, "{what} {}", line.text);
        assert!(
            line.text.chars().count() <= line.max_chars,
            "{what} is clipped"
        );
        for button in full.buttons.iter().skip(bare.buttons.len()) {
            assert!(!overlap(at, button.rect), "{what} covers {}", button.label);
        }
        for panel in panels {
            assert!(!overlap(at, panel.rect), "{what} covers {:?}", panel.rect);
        }
        for label in &labels {
            assert!(
                !overlap(at, label_box(label)),
                "{what} covers {}",
                label.text
            );
        }
    }
    for pair in status.windows(2) {
        assert!(!overlap(label_box(pair[0]), label_box(pair[1])), "{what}");
    }
    told(&status)
}

#[test]
fn a_long_status_keeps_every_word_under_each_tab() {
    let mut tablet = tablet_with_route(12);
    assert!(tablet.status_banner.ends_with("QZX11"));
    for tab in EfbTab::ALL {
        tablet.tab = tab;
        for size in LANDSCAPE {
            assert_eq!(
                check_dock(size, &tablet),
                drawn(&tablet.status_banner),
                "{size:?}"
            );
        }
    }
}

#[test]
fn a_status_without_end_stops_above_what_each_tab_draws() {
    let mut tablet = tablet_with_route(400);
    for tab in EfbTab::ALL {
        tablet.tab = tab;
        for size in LANDSCAPE {
            assert!(
                check_dock(size, &tablet).ends_with("..."),
                "{size:?} {tab:?}"
            );
        }
    }
    tablet.tab = EfbTab::Route;
    for listing in [false, true] {
        tablet.omni_focused = listing;
        for size in LANDSCAPE.into_iter().chain(PORTRAIT) {
            assert!(
                check_dock(size, &tablet).ends_with("..."),
                "{size:?} {listing}"
            );
        }
    }
}

#[test]
fn a_portrait_tablet_tells_more_than_one_line_of_what_was_not_found() {
    let tablet = tablet_with_route(6);
    for size in PORTRAIT {
        assert_eq!(
            check_dock(size, &tablet),
            drawn(&tablet.status_banner),
            "{size:?}"
        );
    }
}

#[test]
fn a_short_status_is_one_line_at_the_foot_of_the_dock() {
    let DockFoot { body, labels } = dock_foot("CLEARED ROUTE", DOCK, 170.0);
    let [label] = labels.as_slice() else {
        panic!("{labels:?}");
    };
    assert_eq!(label.text, "CLEARED ROUTE");
    assert_eq!(label.at, [16.0, 8.0 + 633.6 - 13.0]);
    assert_eq!(label.size, 7.6);
    assert_eq!(body, [16.0, 89.0, 292.0, 633.6 - 106.0]);
}

#[test]
fn the_body_gives_up_exactly_the_height_of_the_lines_added() {
    let words = "NOT FOUND ".repeat(12);
    let one = dock_foot("NOT FOUND", DOCK, 170.0);
    let many = dock_foot(&words, DOCK, 170.0);
    let added = many.labels.len() - 1;
    assert_eq!(added, 2, "{many:?}");
    assert!((one.body[3] - many.body[3] - added as f32 * LINE_H).abs() < 1e-3);
    assert_eq!(
        one.labels[0].at, many.labels[added].at,
        "the last line stays"
    );
    let gap = |foot: &DockFoot| foot.labels[0].at[1] - foot.body[1] - foot.body[3];
    assert!((gap(&one) - gap(&many)).abs() < 1e-3);
}

#[test]
fn the_smallest_dock_keeps_its_body_and_marks_the_status_as_cut() {
    let small = [8.0, 8.0, 308.0, 160.0];
    let long = "PANEL ROUTE LOADED (14 WPT) NOT FOUND: QZX00, QZX01, QZX02";
    let foot = dock_foot(long, small, 170.0);
    assert_eq!(foot.body, dock_foot("CLEARED ROUTE", small, 170.0).body);
    let lines: Vec<&EfbLabel> = foot.labels.iter().collect();
    assert_eq!(told(&lines), "PANEL ROUTE LOADED 14 WPT NOT FOUND QZX00...");

    let (_, chrome) = laid_out(
        [150, 900],
        EfbDisplayMode::ExpandedEfb,
        &tablet_with_route(12),
    );
    assert_eq!(
        chrome.panels[0].rect[3], 160.0,
        "a window this narrow has that dock"
    );
    let status: Vec<&EfbLabel> = chrome.labels.iter().filter(|l| l.size == TEXT).collect();
    assert_eq!(
        told(&status),
        "PANEL ROUTE LOADED 14 WPT NOT FOUND QZX00..."
    );
}

#[test]
fn the_corner_pill_tells_the_distance_and_marks_a_longer_line_as_cut() {
    let mut tablet = tablet_with_route(3);
    let leg = laid_out([1280, 720], EfbDisplayMode::CompactCorner, &tablet).1;
    tablet.tokens.clear();
    let told_by_panel = laid_out([1280, 720], EfbDisplayMode::CompactCorner, &tablet).1;
    assert!(leg.labels[0].text.contains(" 12.0NM"), "{:?}", leg.labels);
    for chrome in [leg, told_by_panel] {
        let ([pill], [line]) = (chrome.panels.as_slice(), chrome.labels.as_slice()) else {
            panic!(
                "one pill with one line: {:?} {:?}",
                chrome.panels, chrome.labels
            );
        };
        assert!(line.text.ends_with("..."), "{}", line.text);
        assert!(line.text.chars().count() <= line.max_chars);
        let ([x, _, w, _], [px, _, pw, _]) = (label_box(line), pill.rect);
        assert!(x >= px && x + w <= px + pw, "{} leaves its pill", line.text);
    }

    tablet.status_banner = "PANEL ROUTE LOADED (2 WPT)".to_owned();
    let short = laid_out([1280, 720], EfbDisplayMode::CompactCorner, &tablet).1;
    assert_eq!(
        short.labels[0].text,
        glyph_safe(&tablet.status_banner, usize::MAX)
    );
}

#[test]
fn the_corner_pill_tells_the_code_of_the_panel_link_before_the_leg() {
    let mut tablet = tablet_with_route(3);
    tablet.status_banner = "EFB PANEL CODE 040917".to_owned();
    let chrome = laid_out([1280, 720], EfbDisplayMode::CompactCorner, &tablet).1;
    assert_eq!(chrome.labels[0].text, "EFB PANEL CODE 040917");
}

#[test]
fn the_tabs_buttons_stay_where_a_click_finds_them_under_a_grown_status() {
    let tablet = tablet_with_route(12);
    let (_, chrome) = laid_out([1280, 720], EfbDisplayMode::ExpandedEfb, &tablet);
    let clear = chrome
        .buttons
        .iter()
        .find(|b| b.command == EfbCommand::Plan(EfbPlanAction::ClearRoute));
    let [x, y, w, h] = clear.expect("the route tab clears its route").rect;
    let at = [f64::from(x + w * 0.5), f64::from(y + h * 0.5)];
    assert_eq!(
        chrome.hit(at, [1280, 720]),
        clear.map(|b| EfbHit::Button(b.command))
    );
}
