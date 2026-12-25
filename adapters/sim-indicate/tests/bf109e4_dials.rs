//! Every dial of the Bf 109 E-4 prints in the lettering its pack pins.
//!
//! A character that the typeface lacks refuses the whole face, and the simulator
//! then shows an empty case without a hand.

use std::error::Error;

use sim_indicate::{FaceTable, PanelArtwork, PanelDials, Typeface, bake_face};
use syspack::InstrumentPackDocument;

const INSTRUMENTS: &[u8] =
    include_bytes!("../../../instruments/luftwaffe-1940-fighter/instruments.json");
const ARTWORK: &[u8] = include_bytes!("../../../instruments/luftwaffe-1940-fighter/artwork.json");
const LETTERING: &[u8] = include_bytes!("../../../typefaces/us-ms33558/us-ms33558.idtf");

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
    for slot in dials.slots() {
        let face = bake_face(&slot.dial, 256, &table)
            .map_err(|err| format!("{} does not print: {err}", slot.name))?;
        let bright = face
            .rgba
            .chunks(4)
            .filter(|p| p.iter().take(3).all(|c| *c > 120));
        assert!(bright.count() > 20, "{} is empty", slot.name);
    }
    Ok(())
}
