//! Imagery that may only be looked at stays in the outside view, whatever a panel and its
//! avionics try with what they are given.

use sim_maplibre::{
    BuiltinAirframe, GoogleTilesStatus, MapStyle, TruthSceneConfig, TruthSceneMap, UsdAircraftAsset,
};

use super::*;
use crate::tests::two_axis::panel::COLOUR;

const WINDOW: [u32; 2] = [640, 360];

/// The bench with the outside view set to show such imagery, once the panel was drawn.
fn with_imagery() -> Option<(Bench, Seen)> {
    let (mut bench, seen) = on_a_screen(WINDOW)?;
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.set_google_3dtiles(Some(display_only_imagery()), true);
    bench.fly(0.1, FRAME_S, CRUISE).unwrap();
    bench.draw_blocking(1).unwrap();
    Some((bench, seen))
}

fn outside(bench: &Bench) -> GoogleTilesStatus {
    let maps = bench.screen.as_ref().unwrap().rig.maps().unwrap();
    maps.google_3dtiles_status()
}

/// A panel that builds an outside view of its own on the engine it is given gets the open
/// tiles there and nothing else.
#[test]
fn the_engine_of_a_panel_takes_no_such_imagery() {
    let Some((bench, seen)) = with_imagery() else {
        return;
    };
    assert_ne!(outside(&bench), GoogleTilesStatus::Disabled);
    let engine = seen.panel.borrow().maps.clone().unwrap().runtime;
    for engine in [engine.clone(), engine.for_open_tiles()] {
        let mut scene = TruthSceneMap::new(
            &engine,
            MapStyle::default(),
            TruthSceneConfig {
                otw_size: [64, 48],
                sensor_size: [64, 48],
                ..TruthSceneConfig::default()
            },
            UsdAircraftAsset::builtin(BuiltinAirframe::C172).unwrap(),
        )
        .unwrap();
        scene.set_google_3dtiles(Some(display_only_imagery()));
        assert_eq!(scene.google_3dtiles_status(), GoogleTilesStatus::Disabled);
    }
}

/// The avionics look heights up in the ground the wheels stand on, with such imagery in the
/// outside view as without it.
#[test]
fn the_ground_of_the_avionics_is_the_one_under_the_wheels() {
    let Some((mut bench, _)) = on_a_screen(WINDOW) else {
        return;
    };
    for imagery in [None, Some(display_only_imagery())] {
        let rig = &mut bench.screen.as_mut().unwrap().rig;
        rig.set_google_3dtiles(imagery, true);
        bench.stand_at("KDOV").unwrap();
        bench.fly(1.0, FRAME_S, ControlInputs::default()).unwrap();
        bench.draw_blocking(1).unwrap();
        let above_m = state(&bench).seen.unwrap().above_ground_m.unwrap();
        assert!((0.5..2.5).contains(&above_m), "{above_m} m above it");
    }
}

#[test]
fn a_picture_shows_the_panel_and_is_refused_with_such_imagery() {
    let Some((mut bench, _)) = on_a_screen(WINDOW) else {
        return;
    };
    let folder = std::env::temp_dir().join(format!("simulate-panel-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (allowed, refused) = (folder.join("allowed.png"), folder.join("refused.png"));
    bench.draw_blocking(2).unwrap();
    bench.save_picture_blocking(&allowed).unwrap();
    let picture = image::open(&allowed).unwrap().to_rgba8();
    assert_eq!(picture.get_pixel(320, 300).0, COLOUR);
    assert_ne!(picture.get_pixel(200, 60).0, COLOUR);

    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.set_google_3dtiles(Some(display_only_imagery()), true);
    assert!(bench.save_picture_blocking(&refused).is_err());
    assert!(!refused.exists());
    std::fs::remove_dir_all(&folder).unwrap();
}
