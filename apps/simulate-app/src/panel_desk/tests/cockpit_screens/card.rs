//! Pictures that are on the graphics card already.

use super::*;

/// The device the bench draws on, and another one of the same adapter.
fn devices(bench: &Bench) -> [wgpu::Device; 2] {
    let gpu = &bench.screen.as_ref().unwrap().gpu;
    let other = gpu.adapter.request_device(&Default::default());
    let (other, _) = pollster::block_on(other).unwrap();
    [gpu.device.clone(), other]
}

#[test]
fn a_picture_on_the_graphics_card_is_shown_as_one_in_memory_and_does_not_wait() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    let docked = quads(&bench);
    look_down(&mut bench, 25.0);
    let in_memory = green(&bench);
    assert!(in_memory > 40_000);
    let [device, _] = devices(&bench);

    deck.borrow_mut().card = Some(device);
    deck.borrow_mut().blue = true;
    look_down(&mut bench, 25.0);
    let old = green(&bench);
    assert!(
        old * 100 < in_memory,
        "{old} pixels: all change in one frame"
    );
    deck.borrow_mut().blue = false;
    look_down(&mut bench, 25.0);
    let on_card = green(&bench);
    let apart = on_card.abs_diff(in_memory);
    assert!(
        apart * 100 < in_memory,
        "{on_card} pixels, {in_memory} from memory"
    );
    assert!(quads(&bench) < docked, "the captain reads the flight deck");
}

#[test]
fn a_texture_of_another_device_leaves_the_screen_dark() {
    let Some((mut bench, deck)) = longitude() else {
        return;
    };
    let docked = quads(&bench);
    look_down(&mut bench, 25.0);
    let lit = green(&bench);
    let [own, other] = devices(&bench);
    for (device, readable) in [(other, false), (own, true)] {
        deck.borrow_mut().card = Some(device);
        // Another colour and back, so that the pictures are made on that device.
        for blue in [true, false] {
            deck.borrow_mut().blue = blue;
            look_down(&mut bench, 25.0);
        }
        let shown = green(&bench);
        assert_eq!(shown * 2 > lit, readable, "{shown} of {lit} pixels");
        assert_eq!(quads(&bench) < docked, readable, "the dock comes back");
    }
}
