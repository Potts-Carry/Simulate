use super::{ControlsTone, MapGround, controls_tone};

const ICE: f64 = 0.95;
const PAPER: f64 = 0.8;
const NEITHER: f64 = 0.5;
const SEA: f64 = 0.1;

#[test]
fn a_chart_covers_the_surface_below_it() {
    for surface in ["vectorDark", "terrain", "satellite"] {
        for chart in ["vfr", "ifrLow", "ifrHigh"] {
            assert_eq!(MapGround::of_layers(surface, chart), MapGround::Chart);
        }
    }
    assert_eq!(MapGround::of_layers("satellite", "none"), MapGround::Photo);
    assert_eq!(MapGround::of_layers("terrain", "none"), MapGround::Relief);
    assert_eq!(MapGround::of_layers("vectorDark", "none"), MapGround::Dark);
}

const TONES: [ControlsTone; 3] = [
    ControlsTone::Dark,
    ControlsTone::Shaded,
    ControlsTone::Light,
];

#[test]
fn controls_over_anything_but_paper_keep_their_tone_however_bright_it_is() {
    for now in TONES {
        for brightness in [SEA, ICE] {
            assert_eq!(
                controls_tone(MapGround::Dark, brightness, now),
                ControlsTone::Dark
            );
            for ground in [MapGround::Photo, MapGround::Planet, MapGround::Outlook] {
                assert_eq!(
                    controls_tone(ground, brightness, now),
                    ControlsTone::Shaded,
                    "{ground:?}"
                );
            }
        }
    }
}

#[test]
fn controls_over_paper_are_light_and_end_with_it() {
    for ground in [MapGround::Chart, MapGround::Relief] {
        for now in TONES {
            assert_eq!(controls_tone(ground, PAPER, now), ControlsTone::Light);
            assert_eq!(controls_tone(ground, SEA, now), ControlsTone::Shaded);
        }
    }
}

#[test]
fn a_map_that_is_neither_light_nor_dark_changes_nothing() {
    for now in [ControlsTone::Shaded, ControlsTone::Light] {
        assert_eq!(controls_tone(MapGround::Chart, NEITHER, now), now);
    }
}
