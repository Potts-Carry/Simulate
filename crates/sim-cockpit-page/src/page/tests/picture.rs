use super::*;
use crate::scale::FINGER_MM;

/// Every page there is to look at: every surface, with the checklists shown, one open and
/// hidden, every panel, and every sheet scrolled from its top to its bottom.
fn every_page(mut check: impl FnMut(&Drawing, &str)) {
    for surface in SURFACES {
        for lists in ["all", "open", "hidden"] {
            let mut desk = Desk::new(surface);
            match lists {
                "open" => assert!(desk.page.open_list(0)),
                "hidden" => {
                    let key = desk.text("CHECKLISTS");
                    desk.tap(key);
                }
                _ => {}
            }
            for panel in [KINDS, BREAKER_PANEL, FOUR] {
                desk.page.open = panel;
                let frame = desk.page.frame();
                let middle = frame
                    .sheet
                    .centre()
                    .map(|mm| desk.page.surface.scale.px(mm));
                let mut last = None;
                for screen in 0.. {
                    let drawing = desk.draw();
                    let name = format!("{surface:?}, lists {lists}, panel {panel}, {screen}");
                    check(&drawing, &name);
                    if last.as_ref() == Some(&drawing) {
                        assert!(screen < 90, "{name}: the sheet has no end");
                        break;
                    }
                    last = Some(drawing);
                    desk.with(|page, view, _| page.wheel(view, middle, 5.0));
                }
            }
        }
    }
}

/// The texts of a sheet that are seen at all.
fn seen(drawing: &Drawing) -> impl Iterator<Item = (Rect, Vec<&Text>)> {
    drawing.sheets.iter().map(|sheet| {
        let texts = sheet.shapes.iter().filter_map(|shape| match shape {
            Shape::Text(text) if text.extent().meets(&sheet.clip) => Some(text),
            _ => None,
        });
        (sheet.clip, texts.collect())
    })
}

#[test]
fn every_page_says_that_it_is_for_simulation_only() {
    every_page(|drawing, name| {
        let notice = drawing
            .texts()
            .find(|(text, _)| text.text == "FOR SIMULATION ONLY");
        let extent = notice.unwrap().0.extent();
        let [width, height] = drawing.size;
        assert!(extent.x >= 0.0 && extent.right() <= width, "{name}");
        assert!(extent.y >= 0.0 && extent.bottom() <= height, "{name}");
    });
}

#[test]
fn no_text_is_cut_off_at_a_side_or_lies_on_another() {
    every_page(|drawing, name| {
        for (clip, texts) in seen(drawing) {
            for (at, text) in texts.iter().enumerate() {
                let extent = text.extent();
                let inside = extent.x >= clip.x - 0.5 && extent.right() <= clip.right() + 0.5;
                assert!(inside, "{name}: {}", text.text);
                for other in &texts[at + 1..] {
                    let apart = !extent.inset(0.2).meets(&other.extent());
                    assert!(apart, "{name}: {} and {}", text.text, other.text);
                }
            }
        }
    });
}

#[test]
fn every_page_can_be_written_as_scenes() {
    every_page(|drawing, name| {
        let scenes = drawing.scenes().unwrap();
        assert!(scenes.len() >= 3, "{name}");
    });
}

#[test]
fn the_parts_of_a_page_lie_beside_one_another_within_what_the_system_leaves_free() {
    for (size, factor) in SURFACES {
        let mut desk = Desk::new((size, factor));
        desk.page
            .resize(size, Scale::of_window(factor), [30.0, 60.0, 20.0, 40.0]);
        let scale = desk.page.surface.scale;
        let frame = desk.page.frame();
        let free = Rect::new(
            scale.mm(30.0),
            scale.mm(60.0),
            scale.mm(size[0] - 50.0),
            scale.mm(size[1] - 100.0),
        );
        let (lists_key, pane) = (frame.lists_key.unwrap(), frame.pane.unwrap());
        for key in [
            lists_key,
            frame.close_key,
            frame.rail().up,
            frame.rail().down,
        ] {
            assert!(key.w >= FINGER_MM && key.h >= FINGER_MM);
        }
        let parts = [
            frame.words,
            lists_key,
            frame.close_key,
            frame.tabs,
            frame.title,
            frame.sheet,
            pane,
            frame.foot,
        ];
        for (at, part) in parts.iter().enumerate() {
            assert!(
                part.x >= free.x && part.right() <= free.right() + 0.01,
                "{part:?}"
            );
            assert!(
                part.y >= free.y && part.bottom() <= free.bottom() + 0.01,
                "{part:?}"
            );
            for other in &parts[at + 1..] {
                assert!(!part.inset(0.01).meets(other), "{part:?} and {other:?}");
            }
        }
    }
}

#[test]
fn an_indicator_without_a_value_says_so_and_shows_no_number() {
    let mut desk = Desk::window();
    // The amperes, the oxygen and the door valve tell nothing.
    let without = |drawing: &Drawing| {
        drawing
            .texts()
            .filter(|(text, _)| text.text == "NO VALUE")
            .count()
    };
    assert_eq!(without(&desk.draw()), 3);
    assert!(desk.draw().says("24.3 V"));
    desk.told[0] = None;
    assert_eq!(without(&desk.draw()), 4);
    assert!(!desk.draw().says("24.3 V"));
    assert!(!desk.draw().says("0.0 V"));
}

#[test]
fn a_lamp_shows_its_caption_lit_and_dark() {
    let mut desk = Desk::window();
    let colour = |desk: &mut Desk| {
        let drawing = desk.draw();
        let text = drawing
            .texts()
            .find(|(text, _)| text.text == "OIL PRESSURE LOW");
        text.unwrap().0.colour
    };
    let lit = colour(&mut desk);
    let oil = desk
        .signals
        .iter()
        .position(|signal| signal.name == "oil")
        .unwrap();
    desk.told[oil] = Some(0.0);
    let dark = colour(&mut desk);
    assert_ne!(lit, dark);
    // Without a value it is dark too, and struck through, not merely dark.
    let shapes = |desk: &mut Desk| -> usize {
        desk.draw()
            .sheets
            .iter()
            .map(|sheet| sheet.shapes.len())
            .sum()
    };
    let before = shapes(&mut desk);
    desk.told[oil] = None;
    assert_eq!(colour(&mut desk), dark);
    assert!(shapes(&mut desk) > before);
}

#[test]
fn the_present_item_is_pointed_at_on_its_panel_and_in_the_list_of_panels() {
    let mut desk = Desk::window();
    let pointed = |desk: &mut Desk| {
        let mut found: Vec<usize> = Vec::new();
        for (nth, sheet) in desk.draw().sheets.iter().enumerate() {
            let marked = sheet.shapes.iter().any(|shape| {
                matches!(shape, Shape::Box { edge: Some(edge), .. } if edge.colour == paint::POINTED)
                    || matches!(shape, Shape::Box { fill: Some(fill), .. } if *fill == paint::POINTED)
            });
            if marked {
                found.push(nth);
            }
        }
        found
    };
    // The sheets are the page itself, the list of panels, the panel and the checklist.
    assert!(pointed(&mut desk).is_empty());
    // The first item of the third list is about the thrust lever.
    desk.page.open_list(2);
    desk.go_to("thrust.left");
    assert_eq!(pointed(&mut desk), [1, 2, 3]);
    desk.go_to("light.taxi");
    assert_eq!(pointed(&mut desk), [1, 3]);
}

#[test]
fn the_same_page_and_cockpit_are_the_same_picture_and_the_same_actions() {
    let run = || {
        let mut desk = Desk::window();
        let mut actions = Vec::new();
        for (control, target) in [
            ("start.left", 2),
            ("thrust.left", 1),
            ("dump", 0),
            ("dump", 2),
        ] {
            let at = desk.go_to(control)[target];
            actions.extend(desk.tap(at).actions);
        }
        desk.page.open_list(0);
        (desk.draw(), actions)
    };
    let (one, other) = (run(), run());
    assert_eq!(one, other);
    assert!(!one.1.is_empty());
}
