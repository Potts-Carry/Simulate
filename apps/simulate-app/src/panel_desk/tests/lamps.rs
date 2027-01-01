//! The lamps on the panel of the glass 172S, from the avionics that light them to the window.

use sim_avionics_bay::{LampLight, PanelLamp};

use super::cockpit_screens::{WINDOW, head_down, look_again, look_down, seated_with_sets_of};
use super::skyhawks::{
    AT_THE_PANEL_DEG, controls_by_pixel, controls_of, listed, places_for_controls,
};
use super::*;

/// A pixel that is brighter by no more than this counts as it was.
const UNSEEN: f64 = 6.0;
/// By how much a light above a key has to get brighter to be plain to see by day.
const PLAIN: f64 = 60.0;
/// All parts of white light are above this share of the greatest.
const WHITE: f64 = 0.8;
/// How long a frame of the window lasts.
const REFRESH_S: f64 = 1.0 / 60.0;
const BLUE: [f32; 3] = [0.0, 0.1, 1.0];

/// The pixels of the window in which a lamp is seen to be lit.
#[derive(Debug)]
struct Glow {
    /// The middle of it, in pixels.
    at: [f64; 2],
    /// The red, green and blue that the lamp adds there, as shares of the greatest of them.
    added: [f64; 3],
    /// The same of what is seen there: the light and the lens, which has a colour of its own.
    seen: [f64; 3],
    /// By how much the pixel that changes most gets brighter.
    most: f64,
}

/// The window with the panel in it as the flight stands, by its pixels.
fn picture(bench: &mut Bench) -> Vec<[u8; 4]> {
    look_again(bench, WINDOW, head_down(AT_THE_PANEL_DEG));
    let maps = bench.screen.as_ref().unwrap().rig.maps().unwrap();
    let truth = maps.truth();
    let rgba = truth.read_slot_rgba(truth.otw_slot()).unwrap();
    rgba.as_chunks::<4>().0.to_vec()
}

/// The window with the lamp in place `nth` lit in `light` and all others dark.
fn with_one_lit(bench: &mut Bench, nth: usize, light: LampLight) -> Vec<[u8; 4]> {
    let mut lamps = vec![LampLight::default(); nth];
    lamps.push(light);
    set(bench).state.lamps = lamps;
    picture(bench)
}

/// The part of the window that the units with the lamps take up, by its corners. Beside them the
/// ground outside may still be loading.
fn units(keys: &[([u32; 2], String)]) -> [[u32; 2]; 2] {
    let on_them = keys.iter().filter(|(_, key)| {
        let (unit, _) = key.split_once('.').unwrap();
        ["audio_panel", "mode_controller"].contains(&unit)
    });
    let pixels: Vec<_> = on_them.map(|(at, _)| *at).collect();
    let low = [0, 1].map(|i| pixels.iter().map(|at| at[i]).min().unwrap());
    let high = [0, 1].map(|i| pixels.iter().map(|at| at[i]).max().unwrap());
    // The lights of the topmost keys stand above them.
    [[low[0], low[1] - 8], high]
}

/// What is brighter in `lit` than in `dark` between the corners `within`.
fn glow(dark: &[[u8; 4]], lit: &[[u8; 4]], within: [[u32; 2]; 2]) -> Option<Glow> {
    let (mut at, mut added, mut seen) = ([0.0; 2], [0.0; 3], [0.0; 3]);
    let (mut all, mut brightest) = (0.0, 0.0_f64);
    let [low, high] = within;
    for (nth, (dark, lit)) in dark.iter().zip(lit).enumerate() {
        let nth = u32::try_from(nth).unwrap();
        let pixel = [nth % WINDOW[0], nth / WINDOW[0]];
        let inside = |i: usize| (low[i]..=high[i]).contains(&pixel[i]);
        let more = [0, 1, 2].map(|c| i32::from(lit[c]) - i32::from(dark[c]));
        let most = f64::from(more.into_iter().max().unwrap());
        if inside(0) && inside(1) && most > UNSEEN {
            at = [0, 1].map(|i| at[i] + most * f64::from(pixel[i]));
            added = [0, 1, 2].map(|c| added[c] + f64::from(more[c]));
            seen = [0, 1, 2].map(|c| seen[c] + most * f64::from(lit[c]));
            all += most;
            brightest = brightest.max(most);
        }
    }
    let shares = |of: [f64; 3]| of.map(|part| part / of.into_iter().fold(0.0, f64::max));
    (all > 0.0).then(|| Glow {
        at: at.map(|part| part / all),
        added: shares(added),
        seen: shares(seen),
        most: brightest,
    })
}

/// The glow stands right above the `key`.
fn stands_above(glow: &Glow, key: &str, keys: &[([u32; 2], String)]) {
    let of_the_key = keys.iter().filter(|(_, name)| name == key);
    let [across, down]: [Vec<_>; 2] = [0, 1].map(|i| {
        let along = of_the_key.clone().map(|(at, _)| f64::from(at[i]));
        along.collect()
    });
    let end = |of: &[f64], better: fn(f64, f64) -> f64| of.iter().copied().reduce(better).unwrap();
    let (left, right) = (end(&across, f64::min), end(&across, f64::max));
    let top = end(&down, f64::min);
    let [x, y] = glow.at;
    let stands = (left..=right).contains(&x) && (top - 8.0..=top + 1.0).contains(&y);
    assert!(stands, "{key}, {left} to {right}, {top}: {glow:?}");
}

/// N642SP over the panel, with avionics that have all of its lamps and controls, and the lamps in
/// the order in which they have them; nothing on a computer that cannot draw.
fn seated() -> Option<(Bench, Vec<PanelLamp>)> {
    let lamps = listed("lamps").into_iter().map(|lamp| {
        let (unit, name) = lamp["id"].as_str().unwrap().split_once('.').unwrap();
        PanelLamp::new(unit, name, name)
    });
    let lamps: Vec<_> = lamps.collect();
    let maker = TwoAxisMaker::for_livery("none")
        .with_controls(controls_of(&places_for_controls()))
        .with_lamps(lamps.clone());
    let (mut bench, _) = seated_with_sets_of(maker, "c172s", Equipment::default())?;
    look_down(&mut bench, AT_THE_PANEL_DEG);
    look_down(&mut bench, AT_THE_PANEL_DEG);
    Some((bench, lamps))
}

#[test]
fn each_lamp_of_the_glass_tail_lights_up_in_its_place_and_colour() {
    let Some((mut bench, lamps)) = seated() else {
        return;
    };
    let keys = controls_by_pixel(&bench, 0.0);
    let within = units(&keys);
    let is_plain = |glow: &Glow| {
        let is_white = glow.added.iter().all(|part| *part > WHITE);
        is_white && glow.most > PLAIN
    };
    let (mut markers, mut scale) = (Vec::new(), Vec::new());
    for (nth, lamp) in lamps.iter().enumerate() {
        let id = lamp.id();
        let dark = picture(&mut bench);
        let mut lit_in = |colour| {
            let light = LampLight {
                brightness: 1.0,
                colour,
            };
            let lit = with_one_lit(&mut bench, nth, light);
            glow(&dark, &lit, within).unwrap_or_else(|| panic!("{id} stays dark"))
        };
        let white = lit_in([1.0; 3]);
        if lamp.name.starts_with("marker_") {
            markers.push((lamp.name.clone(), white));
        } else if lamp.name.starts_with("scale_") {
            assert!(is_plain(&white), "{id}: {white:?}");
            scale.push(white);
        } else {
            stands_above(&white, &id, &keys);
            assert!(is_plain(&white), "{id}: {white:?}");
            let blue = lit_in(BLUE);
            let [red, _, most] = blue.added;
            assert!(most == 1.0 && red < 0.5, "{id}: {blue:?}");
        }
        set(&mut bench).state.lamps.clear();
        let left = glow(&dark, &picture(&mut bench), within);
        assert!(left.is_none(), "{id} went out: {left:?}");
    }
    // The bars of the scale stand one on the other, the first of them at the bottom.
    let on_the_next = |bars: &[Glow]| {
        let [below, above] = [0, 1].map(|i| bars[i].at);
        below[1] - above[1] > 1.0 && (below[0] - above[0]).abs() < 1.0
    };
    assert!(
        scale.len() == 8 && scale.windows(2).all(on_the_next),
        "{scale:?}"
    );
    let [(outer, blue), (middle, amber), (inner, white)] = markers.as_slice() else {
        panic!("{markers:?}");
    };
    let names = [outer, middle, inner].map(String::as_str);
    assert_eq!(names, ["marker_outer", "marker_middle", "marker_inner"]);
    // One below the other, in the order in which an aircraft on its approach passes them.
    let in_order = blue.at[1] < amber.at[1] && amber.at[1] < white.at[1];
    assert!(in_order, "{markers:?}");
    let [red, green, most] = blue.seen;
    assert!(red < green && green < 0.9 && most == 1.0, "{blue:?}");
    let [most, green, blue] = amber.seen;
    assert!(blue < green && green < 0.9 && most == 1.0, "{amber:?}");
    assert!(white.seen.iter().all(|part| *part > WHITE), "{white:?}");
}

/// A slow computer draws the view with every other frame only, and the instruments with each.
#[test]
fn a_lamp_changes_in_a_frame_that_keeps_the_view() {
    let Some((mut bench, lamps)) = seated() else {
        return;
    };
    let within = units(&controls_by_pixel(&bench, 0.0));
    let rig = &mut bench.screen.as_mut().unwrap().rig;
    rig.limit_scenery_to_30_hz();
    let next_frame = |bench: &mut Bench, light: LampLight| {
        bench.fly(REFRESH_S, REFRESH_S, CRUISE).unwrap();
        let rig = &mut bench.screen.as_mut().unwrap().rig;
        rig.offer_display_refresh(REFRESH_S);
        set(bench).state.lamps = vec![light; lamps.len()];
        let seen = picture(bench);
        let maps = bench.screen.as_ref().unwrap().rig.maps().unwrap();
        (seen, maps.truth().last_otw_stamp().unwrap().instant)
    };
    for lit in [false, true] {
        let (view, seen_at) = next_frame(&mut bench, LampLight::default());
        let light = LampLight::white(if lit { 1.0 } else { 0.0 });
        let (kept, still_at) = next_frame(&mut bench, light);
        assert_eq!(seen_at, still_at, "the view is drawn again");
        assert_eq!(glow(&view, &kept, within).is_some(), lit);
    }
}
