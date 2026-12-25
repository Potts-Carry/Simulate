use super::*;
use crate::made_up;
use crate::scale::FINGER_MM;

/// Sheets as wide as the narrowest the page makes, a telephone's, and up to a large window's.
const WIDTHS: [f32; 6] = [36.0, 41.0, 80.0, 101.5, 180.0, 340.0];

fn every(check: impl Fn(&PanelLayout, &str)) {
    let cockpit = made_up::cockpit();
    for (panel, on) in cockpit.panels.iter().enumerate() {
        for width in WIDTHS {
            let layout = PanelLayout::new(&cockpit, panel, width);
            check(&layout, &format!("panel {} at {width} mm", on.id));
        }
    }
}

fn overlap(one: &Rect, other: &Rect) -> bool {
    one.inset(0.01).meets(other)
}

#[test]
fn everything_of_a_panel_is_on_its_sheet_in_the_order_of_the_data() {
    let cockpit = made_up::cockpit();
    for (panel, on) in cockpit.panels.iter().enumerate() {
        let layout = PanelLayout::new(&cockpit, panel, 100.0);
        let things: Vec<Thing> = layout.things().map(|(thing, _)| thing).collect();
        let indicators = (0..on.indicators.len()).map(|at| Thing::Indicator { panel, at });
        let controls = (0..on.controls.len()).map(|at| {
            Thing::Control(ControlId {
                panel: u16::try_from(panel).unwrap(),
                control: u16::try_from(at).unwrap(),
            })
        });
        let wanted: Vec<Thing> = indicators.chain(controls).collect();
        assert_eq!(things, wanted);
        // In reading order: each is to the right of the one before, or in a row below it.
        let rects: Vec<Rect> = layout.things().map(|(_, rect)| rect).collect();
        for pair in rects.windows(2) {
            let beside = pair[0].y == pair[1].y && pair[0].right() < pair[1].x;
            assert!(beside || pair[0].bottom() < pair[1].y);
        }
    }
}

#[test]
fn cells_lie_on_the_sheet_and_not_on_one_another() {
    every(|layout, name| {
        for (at, cell) in layout.cells.iter().enumerate() {
            let rect = cell.rect;
            assert!(rect.x >= 0.0 && rect.right() <= layout.width, "{name}");
            assert!(
                rect.y >= 0.0 && rect.bottom() <= layout.height + 0.01,
                "{name}"
            );
            for other in &layout.cells[at + 1..] {
                assert!(
                    !overlap(&rect, &other.rect),
                    "{name}: {:?}",
                    cell.label.lines
                );
            }
        }
    });
}

#[test]
fn a_finger_finds_every_place_of_every_control() {
    every(|layout, name| {
        for cell in &layout.cells {
            let what = format!("{name}: {:?}", cell.label.lines);
            assert_eq!(
                cell.zones.is_empty(),
                matches!(cell.thing, Thing::Indicator { .. })
            );
            for (at, zone) in cell.zones.iter().enumerate() {
                assert!(
                    zone.rect.w >= FINGER_MM && zone.rect.h >= FINGER_MM,
                    "{what}"
                );
                let whole = cell.rect;
                assert!(
                    zone.rect.x >= whole.x && zone.rect.right() <= whole.right(),
                    "{what}"
                );
                assert!(
                    zone.rect.y >= whole.y && zone.rect.bottom() <= whole.bottom(),
                    "{what}"
                );
                for other in &cell.zones[at + 1..] {
                    assert!(!overlap(&zone.rect, &other.rect), "{what}");
                }
                let (hit, found) = layout.hit(zone.rect.centre()).unwrap();
                assert_eq!((hit.thing, found), (cell.thing, *zone), "{what}");
            }
        }
    });
}

#[test]
fn what_is_written_in_a_cell_stays_in_it_and_does_not_overlap() {
    every(|layout, name| {
        for cell in &layout.cells {
            let what = format!("{name}: {:?}", cell.label.lines);
            let written = std::iter::once(&cell.label)
                .chain(&cell.names)
                .chain(&cell.lamps);
            let written = written.filter(|name| !name.lines.is_empty());
            let mut rects: Vec<Rect> = written.map(|name| name.rect).collect();
            rects.extend(cell.value);
            rects.extend(cell.guard);
            for (at, rect) in rects.iter().enumerate() {
                assert!(
                    rect.x >= cell.rect.x && rect.right() <= cell.rect.right() + 0.01,
                    "{what}"
                );
                assert!(
                    rect.y >= cell.rect.y && rect.bottom() <= cell.rect.bottom() + 0.01,
                    "{what}"
                );
                for other in &rects[at + 1..] {
                    assert!(!overlap(rect, other), "{what}");
                }
            }
        }
    });
}

#[test]
fn the_labels_of_a_row_end_on_one_line() {
    // Some labels take one line and some two; the breakers under them stand on one line.
    let layout = PanelLayout::new(&made_up::cockpit(), made_up::BREAKER_PANEL, 180.0);
    let first = layout.cells[0].rect.y;
    let row: Vec<&Cell> = layout
        .cells
        .iter()
        .filter(|cell| cell.rect.y == first)
        .collect();
    assert!(row.len() > 5);
    assert!(row.iter().any(|cell| cell.label.lines.len() == 1));
    assert!(row.iter().any(|cell| cell.label.lines.len() > 1));
    assert!(row.iter().all(|cell| cell.face.y == row[0].face.y));
}

#[test]
fn a_panel_that_is_not_there_is_an_empty_sheet() {
    let layout = PanelLayout::new(&made_up::cockpit(), 99, 100.0);
    assert_eq!((layout.height, layout.things().count()), (0.0, 0));
}

#[test]
fn a_value_and_its_height_on_a_slot_belong_together() {
    let slot = Rect::new(0.0, 10.0, 11.0, 38.0);
    let ends = (-10.0, 50.0);
    // The ends lie 3 mm inside the slot, the least at the bottom: 48 - 3 and 10 + 3.
    assert_eq!(height_on(slot, ends, -10.0), 45.0);
    assert_eq!(height_on(slot, ends, 50.0), 13.0);
    assert_eq!(height_on(slot, ends, 20.0), 29.0);
    assert!((value_at(slot, ends, 29.0) - 20.0).abs() < 1e-6);
    assert_eq!(value_at(slot, ends, 100.0), -10.0);
    assert_eq!(value_at(slot, ends, 0.0), 50.0);
}
