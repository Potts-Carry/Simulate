//! Optional instrument-pack artwork shared by the state and graphics
//! adapters. A counter-rotating scale must reverse both its engraved marks
//! and the dial pose without reversing a fuel sender's response.

use std::collections::{BTreeMap, BTreeSet};

use indicate_instrument_analog::{FailurePose, MarkArc, MarkColour, SpecError};
use indicate_instrument_scene::Rgba8;
use serde::Deserialize;
use thiserror::Error;

use super::source::{Law, LawKind, RingSource};
use super::{DialSource, FixedFace, PanelDials};

mod blade;
pub(super) use blade::Blade;
mod flight;
mod heading;
mod indices;
pub(super) use indices::Indices;
mod turn;
mod twin;

impl DialSource {
    /// Blackened tail behind the pivot. Uses the same coordinates and
    /// shaft rotation as the raised paint on the opposite side.
    #[must_use]
    pub fn counterweight(&self, hand: usize) -> Option<&'static [[f32; 2]]> {
        self.blades.get(hand)?.counterweight()
    }

    /// The same painted paddle appears on both sides of the pivot.
    #[must_use]
    pub fn has_opposed_blades(&self, hand: usize) -> bool {
        self.blades.get(hand) == Some(&Blade::Paddle)
    }

    /// Raised portion of a hand in face radii, measured from its hidden
    /// pivot with Y down. The painted tip and the printed scale share the
    /// calibration of the full pointer inside the case.
    #[must_use]
    pub fn raised_blade(&self, hand: usize) -> Option<&'static [[f32; 2]]> {
        if let Some(blade) = self.blades.get(hand) {
            return Some(blade.outline());
        }
        let spec = self.builtin?;
        (hand == 1 && spec.primary == turn::TURN.primary && self.inclinometer().is_some())
            .then_some(turn::BLADE)
    }
}

/// Artwork carried alongside an instrument pack's mechanism document.
#[derive(Default, Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelArtwork {
    /// Printed plates and discs whose artwork is independent of the signal.
    #[serde(default)]
    pub fixed: BTreeMap<String, FixedFace>,
    #[serde(default)]
    profiles: Vec<Profile>,
    /// Cases built of moving plates rather than from the pack's own dials.
    #[serde(default)]
    pub layered: Vec<LayeredCase>,
}

/// Places of a panel that take one layered instrument.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayeredCase {
    /// Name of the instrument among [`crate::analog::profile`]'s.
    pub profile: String,
    /// Places on the model's panel, whether or not the layout lists them.
    pub slots: Vec<String>,
    /// Receiver of a radio instrument, `NAV1` or `NAV2`.
    pub receiver: Option<String>,
}

/// Why a set of markings cannot be used on the specified instruments.
#[derive(Debug, Error)]
pub enum ArtworkError {
    /// A malformed artwork document.
    #[error("invalid instrument artwork")]
    Document(#[from] serde_json::Error),
    /// The profile names a missing, repeated or incompatible slot.
    #[error("instrument artwork does not match slot {0}")]
    Slot(String),
    /// The decorated instrument failed the dial geometry checks.
    #[error("invalid decorated dial in slot {slot}")]
    Spec {
        /// Instrument layout slot.
        slot: String,
        /// Indicate's reason.
        #[source]
        source: SpecError,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    slots: Vec<String>,
    #[serde(default)]
    rings: Vec<Graduation>,
    #[serde(default)]
    daylight: Option<[u8; 3]>,
    #[serde(default)]
    window: Option<heading::Window>,
    tape_emphasis: Option<[f32; 2]>,
    tube_band: Option<[f32; 2]>,
    #[serde(default)]
    flag_at: Option<[f32; 2]>,
    #[serde(default)]
    hub_radius: Option<f32>,
    pressure_scale: Option<super::altimeter::PressureScale>,
    #[serde(default)]
    blades: Vec<Blade>,
    indices: Option<Indices>,
    /// Dial units per turn of an altimeter with one hand and no pressure window.
    single_hand: Option<f32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Graduation {
    numerals: [f32; 2],
    ticks: Vec<[f32; 3]>,
    #[serde(default)]
    counterclockwise: bool,
    /// White line joining the ticks over the sweep of the scale.
    rule: Option<[f32; 2]>,
}

impl Profile {
    fn face(&self, dial: &mut DialSource) -> Option<()> {
        if let Some(window) = self.window {
            dial.builtin = Some(window.dial(dial.builtin?)?);
            dial.off_flag = dial.builtin?.off_flag;
            match window {
                heading::Window::EightDay => {
                    dial.blades
                        .extend([Blade::Hour, Blade::Minute, Blade::Sweep])
                }
                heading::Window::TwinSynchroscope => dial.blades.push(Blade::Paddle),
                _ => {}
            }
        }
        if let Some(band) = self.tube_band {
            dial.fit_inclinometer(band)?;
        }
        if let Some(pair @ [every, size]) = self.tape_emphasis {
            let tape = dial.builtin?.tapes.first()?;
            if !(every > 0.
                && every <= tape.period
                && size > tape.numeral_size
                && size < tape.aperture[3])
            {
                return None;
            }
            dial.tape_emphasis = Some(pair);
        }
        Some(())
    }

    fn apply(&self, dial: &mut DialSource) -> Option<()> {
        self.face(dial)?;
        if let Some(per_turn) = self.single_hand {
            keep_one_hand(dial, per_turn)?;
        }
        if let Some(at @ [x, y]) = self.flag_at {
            let flag = dial.off_flag.as_mut()?;
            if dial.builtin.is_some()
                || (x.abs() + flag.size * 1.625).hypot(y.abs() + flag.size * 0.8) >= 1.
            {
                return None;
            }
            flag.at = at;
        }
        if let Some(scale) = self.pressure_scale {
            scale.install(dial)?;
        }
        if let Some(indices) = self.indices {
            if !indices.fits(dial) || self.pressure_scale.is_some() {
                return None;
            }
            dial.indices = Some(indices);
        }
        if !self.blades.is_empty() {
            if dial.builtin.is_some() || self.blades.len() != dial.pointers.len() {
                return None;
            }
            dial.blades.clone_from(&self.blades);
        }
        if let Some(radius) = self.hub_radius {
            if dial.pointers.is_empty() || !(0.0 < radius && radius <= 0.25) {
                return None;
            }
            for hand in &mut dial.pointers {
                hand.style.hub_radius = radius;
            }
        }
        if self.rings.len() != dial.rings.len() {
            return None;
        }
        for (i, (ring, print)) in dial.rings.iter_mut().zip(&self.rings).enumerate() {
            if print.counterclockwise {
                let hand = dial.pointers.get_mut(i)?;
                if ring.law != hand.law {
                    return None;
                }
                reverse_sweep(&mut ring.law)?;
                hand.law = ring.law.clone();
                if let FailurePose::Park { angle_deg } = &mut hand.on_failure {
                    *angle_deg = 2. * ring.law.reference_deg - *angle_deg;
                }
            }
            print.apply(ring)?;
        }
        if let Some([r, g, b]) = self.daylight {
            for paint in dial
                .rings
                .iter_mut()
                .map(|a| &mut a.paint)
                .chain(dial.legends.iter_mut().map(|a| &mut a.paint))
                .chain(dial.pointers.iter_mut().map(|a| &mut a.style.paint))
            {
                paint.day = Rgba8::rgb(r, g, b);
            }
        }
        Some(())
    }
}

impl Graduation {
    fn apply(&self, ring: &mut RingSource) -> Option<()> {
        [ring.numeral_radius, ring.numeral_size] = self.numerals;
        if self.ticks.len() != ring.ticks.len() {
            return None;
        }
        for (run, &[inside, outside, width]) in ring.ticks.iter_mut().zip(&self.ticks) {
            if !(0. <= inside && inside < outside && outside <= 1. && width > 0. && width < 0.2) {
                return None;
            }
            run.inner = inside;
            run.outer = outside;
            run.width = width;
        }
        if let Some([inner, outer]) = self.rule {
            let LawKind::Points(points) = &ring.law.kind else {
                return None;
            };
            let from = points.first()?.value;
            let to = points.last()?.value;
            if !(0. < inner && inner < outer && outer <= 1. && from < to) {
                return None;
            }
            // Both markings use the dial law so a reversed scale
            // carries the connecting stroke around the same semicircle.
            ring.arcs.push(MarkArc {
                from,
                to,
                colour: MarkColour::White,
                inner,
                outer,
            });
        }
        Some(())
    }
}

/// Leaves an altimeter its longest hand, turning once per `per_turn` dial
/// units, and takes away the pressure window.
fn keep_one_hand(dial: &mut DialSource, per_turn: f32) -> Option<()> {
    let turns = |law: &Law| matches!(law.kind, LawKind::Turns(_));
    if !(per_turn.is_finite() && per_turn > 0.) || !dial.pointers.iter().all(|p| turns(&p.law)) {
        return None;
    }
    let mut hand = dial.pointers.pop()?;
    hand.law.kind = LawKind::Turns(per_turn);
    dial.rings.first_mut()?.law = hand.law.clone();
    dial.pointers = vec![hand];
    dial.window = None;
    Some(())
}

fn reverse_sweep(law: &mut Law) -> Option<()> {
    let LawKind::Points(points) = &mut law.kind else {
        return None;
    };
    for point in points {
        point.angle_deg = -point.angle_deg;
    }
    Some(())
}

impl PanelDials {
    /// Applies each profile to exactly its own slots. The caller receives
    /// the complete decorated set only if all markings and laws agree.
    pub fn printed(mut self, artwork: &PanelArtwork) -> Result<Self, ArtworkError> {
        let mut seen = BTreeSet::new();
        for profile in &artwork.profiles {
            for name in &profile.slots {
                let bad = || ArtworkError::Slot(name.clone());
                if !seen.insert(name) || artwork.fixed.contains_key(name) {
                    return Err(bad());
                }
                let dial = &mut self
                    .slots
                    .iter_mut()
                    .find(|slot| slot.name == *name)
                    .ok_or_else(bad)?
                    .dial;
                profile.apply(dial).ok_or_else(bad)?;
                dial.check().map_err(|source| ArtworkError::Spec {
                    slot: name.clone(),
                    source,
                })?;
            }
        }
        Ok(self)
    }
}
