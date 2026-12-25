//! Every dial of the Bf 109 E-4 prints in the lettering its pack pins.
//!
//! A character that the typeface lacks refuses the whole face, and the simulator
//! then shows an empty case without a hand.

use std::error::Error;

use sim_indicate::{
    FaceBake, FaceTable, PanelArtwork, PanelDials, Typeface, bake_face, bake_tape_strip,
};
use syspack::InstrumentPackDocument;

const INSTRUMENTS: &[u8] =
    include_bytes!("../../../instruments/luftwaffe-1940-fighter/instruments.json");
const ARTWORK: &[u8] = include_bytes!("../../../instruments/luftwaffe-1940-fighter/artwork.json");
const LETTERING: &[u8] = include_bytes!("../../../typefaces/us-ms33558/us-ms33558.idtf");

/// Whether an image carries light print.
fn printed(image: &FaceBake) -> bool {
    let light = |p: &&[u8]| p.iter().take(3).all(|c| *c > 120);
    image.rgba.chunks(4).filter(light).count() > 20
}

#[test]
fn every_dial_of_the_bf109e4_prints_in_its_own_lettering() -> Result<(), Box<dyn Error>> {
    let pack = InstrumentPackDocument::parse(INSTRUMENTS)?;
    let artwork: PanelArtwork = serde_json::from_slice(ARTWORK)?;
    let (dials, refused) = PanelDials::from_pack(&pack, &[]);
    assert!(refused.is_empty(), "{refused:?}");
    let dials = dials.printed(&artwork)?;
    let parsed = [("us-ms33558", Typeface::parse(LETTERING)?)];
    let faces = dials.lettering().faces(&parsed)?;
    let table = FaceTable::new(&faces);
    assert_eq!(dials.slots().len(), pack.layout.len());
    let mut cards = Vec::new();
    for slot in dials.slots() {
        let refused = |err| format!("{} does not print: {err}", slot.name);
        let face = bake_face(&slot.dial, 256, &table).map_err(refused)?;
        // The compass has no print on its fixed face: its card is a drum behind the
        // window, which the simulator prints by itself and turns with the heading.
        let ink = match bake_tape_strip(&slot.dial, 768, &table).map_err(refused)? {
            Some(card) => {
                cards.push(slot.name.as_str());
                printed(&card.image)
            }
            None => printed(&face),
        };
        assert!(ink, "{} is empty", slot.name);
    }
    assert_eq!(cards, ["compass"], "dials with a moving card");
    Ok(())
}
