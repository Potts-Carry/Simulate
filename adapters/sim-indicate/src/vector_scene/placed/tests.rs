//! Scenes keep to their places on a shared screen.

use indicate_instrument_scene::{LayerId, PaintMode, Rgba8, SceneWriter};

use super::*;

/// A scene that fills far more than its own rectangle with `colour`.
fn flood(colour: Rgba8) -> Vec<u8> {
    let mut buf = vec![0; 1_024];
    let mut w = SceneWriter::new(&mut buf).unwrap();
    w.begin_layer(LayerId::Attitude).unwrap();
    w.save().unwrap();
    w.fill_color(colour).unwrap();
    w.rect(PaintMode::Fill, -500.0, -500.0, 1_000.0, 1_000.0)
        .unwrap();
    w.restore().unwrap();
    w.end_layer(LayerId::Attitude).unwrap();
    let n = w.finish();
    buf.truncate(n);
    buf
}

fn tessellated(scenes: &[PlacedScene<'_>]) -> (Result<(), PanelError>, Vec<VectorVertex>) {
    let mut out = Vec::new();
    let done = tessellate_placed_scenes_into(
        scenes.iter().copied(),
        [200.0, 100.0],
        [400, 200],
        (&FaceTable::DEFAULT, &mut GlyphCache::default()),
        &mut out,
    );
    (done, out)
}

#[test]
fn each_scene_is_clipped_to_its_rectangle_and_paints_over_the_ones_before() {
    let (under, over) = (
        flood(Rgba8::rgba(255, 0, 0, 255)),
        flood(Rgba8::rgba(0, 255, 0, 255)),
    );
    let (done, out) = tessellated(&[
        PlacedScene {
            scene: &under,
            rect: [0.0, 0.0, 200.0, 100.0],
        },
        PlacedScene {
            scene: &over,
            rect: [120.0, 10.0, 60.0, 40.0],
        },
    ]);
    done.unwrap();
    // In physical pixels, two to a design unit.
    let clips: Vec<[f32; 4]> = out
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t[0].clip_rect_px)
        .collect();
    let (first, last) = (clips.first().unwrap(), clips.last().unwrap());
    assert_eq!(*first, [0.0, 0.0, 400.0, 200.0]);
    assert_eq!(*last, [240.0, 20.0, 360.0, 100.0]);
    let seam = clips.iter().position(|clip| clip == last).unwrap();
    assert!(clips[..seam].iter().all(|clip| clip == first));
    assert!(clips[seam..].iter().all(|clip| clip == last));
}

/// A screen is never shown with one of its scenes missing.
#[test]
fn one_broken_scene_leaves_the_screen_empty() {
    let good = flood(Rgba8::rgba(255, 0, 0, 255));
    let rect = [0.0, 0.0, 100.0, 100.0];
    let (done, out) = tessellated(&[
        PlacedScene { scene: &good, rect },
        PlacedScene {
            scene: &good[..good.len() - 1],
            rect,
        },
    ]);
    assert!(matches!(done, Err(PanelError::VectorScene { .. })));
    assert!(out.is_empty());
}
