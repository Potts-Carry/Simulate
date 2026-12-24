use indicate_instrument_scene::{Cmd, SceneCmds, validate_layers};

use super::super::Sheet;
use super::*;

const WHITE: Rgba8 = Rgba8::rgb(255, 255, 255);

fn text(words: &str) -> Shape {
    Shape::Text(Text {
        at: [10.0, 20.0],
        size: 7.0,
        align: Align::Left,
        colour: WHITE,
        text: words.to_owned(),
    })
}

fn drawing(shapes: Vec<Shape>) -> Drawing {
    Drawing {
        size: [100.0, 80.0],
        sheets: vec![Sheet {
            clip: Rect::new(5.0, 6.0, 50.0, 40.0),
            shapes,
        }],
    }
}

/// Every text and every clip in the scenes, in order.
fn written(scenes: &[Vec<u8>]) -> (Vec<String>, Vec<[f32; 4]>) {
    let (mut texts, mut clips) = (Vec::new(), Vec::new());
    for scene in scenes {
        validate_layers(scene).unwrap();
        for cmd in SceneCmds::new(scene).unwrap() {
            match cmd.unwrap() {
                Cmd::Text { text, .. } => texts.push(text.to_owned()),
                Cmd::ClipRect { x, y, w, h } => clips.push([x, y, w, h]),
                _ => {}
            }
        }
    }
    (texts, clips)
}

#[test]
fn many_shapes_go_into_several_scenes_and_none_is_lost() {
    let count = 5_000;
    let shapes = (0..count).map(|n| text(&format!("T{n}"))).collect();
    let scenes = drawing(shapes).scenes().unwrap();
    // 1300 to a scene: three full ones and the rest of 1100.
    assert_eq!(scenes.len(), 4);
    let (texts, clips) = written(&scenes);
    let wanted: Vec<String> = (0..count).map(|n| format!("T{n}")).collect();
    assert_eq!(texts, wanted);
    // Each scene is cut off as the sheet is.
    assert_eq!(clips, vec![[5.0, 6.0, 50.0, 40.0]; 4]);
}

#[test]
fn long_shapes_are_counted_by_their_bytes() {
    // 500 points take 4000 bytes: fourteen lines fit into 60000 bytes, the fifteenth
    // does not (15 x 4096 is more).
    let line = Shape::Path {
        points: vec![[1.0, 2.0]; 500],
        stroke: Stroke {
            colour: WHITE,
            width: 1.0,
        },
    };
    let scenes = drawing(vec![line; 15]).scenes().unwrap();
    assert_eq!(scenes.len(), 2);
    assert!(scenes.iter().all(|scene| scene.len() <= SCENE_BYTES));
}

#[test]
fn a_shape_no_scene_holds_is_an_error() {
    let line = Shape::Path {
        points: vec![[0.0, 0.0]; 10_000],
        stroke: Stroke {
            colour: WHITE,
            width: 1.0,
        },
    };
    assert_eq!(drawing(vec![line]).scenes(), Err(SceneError::TooManyPoints));
}

#[test]
fn a_text_longer_than_a_scene_takes_is_cut_between_letters() {
    // 300 signs of two bytes: 125 of them are 250 bytes.
    let (texts, _) = written(&drawing(vec![text(&"°".repeat(300))]).scenes().unwrap());
    assert_eq!(texts, vec!["°".repeat(125)]);
    let odd = format!("A{}", "°".repeat(300));
    let (texts, _) = written(&drawing(vec![text(&odd)]).scenes().unwrap());
    assert_eq!(texts, vec![format!("A{}", "°".repeat(124))]);
}
