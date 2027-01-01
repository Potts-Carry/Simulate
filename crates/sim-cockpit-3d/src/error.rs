//! Error types returned when loading and validating a 3D cockpit manifest.

use thiserror::Error;

/// Why a `cockpit/controls.json` manifest could not be compiled against a cockpit inventory.
#[derive(Debug, Error)]
pub enum Cockpit3dError {
    /// The JSON document failed to parse.
    #[error("failed to parse cockpit controls JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// The manifest schema version is not supported.
    #[error("unsupported cockpit controls schema version {0}; expected 1")]
    UnsupportedSchema(u32),
    /// Two entries in the manifest, controls or carriers, share the same identifier.
    #[error("duplicate cockpit control or carrier `{0}`")]
    DuplicateControl(String),
    /// Two lamps in the manifest have the same name.
    #[error("duplicate cockpit lamp `{0}`")]
    DuplicateLamp(String),
    /// A lamp in the manifest has a part that is another's already.
    #[error("cockpit lamp `{lamp}` has the part `{prim}` of a lamp before it")]
    SharedLampPart {
        /// The later of the two lamps.
        lamp: String,
        /// The USD prim path of the part.
        prim: String,
    },
    /// A manifest control identifier does not exist in the cockpit inventory.
    #[error("cockpit control `{0}` is not present in the inventory")]
    UnknownControl(String),
    /// A touch box or motion definition contains invalid numbers or axes.
    #[error("invalid geometry for control `{control}`: {detail}")]
    InvalidGeometry {
        /// Control identifier.
        control: String,
        /// Specific validation failure.
        detail: &'static str,
    },
    /// A motion travel map is missing a required detent, range endpoint, or mark entry.
    #[error("control `{control}` is missing valid travel entry `{expected}`")]
    MissingTravel {
        /// Control identifier.
        control: String,
        /// Expected key or range specification.
        expected: String,
    },
    /// A motion's travel at the control's rest position is not zero.
    #[error("control `{control}` has non-zero travel ({travel}) at its rest position; expected 0")]
    NonZeroRestTravel {
        /// Control identifier.
        control: String,
        /// Observed travel value at rest.
        travel: f64,
    },
    /// A guard specification is invalid or disagrees with the cockpit inventory.
    #[error("invalid guard for control `{control}`: {detail}")]
    InvalidGuard {
        /// Control identifier.
        control: String,
        /// Specific validation failure.
        detail: String,
    },
    /// A `push` stands at a control that is no knob without ends, or names one that is no
    /// button that springs back.
    #[error("control `{control}` cannot push `{push}`: {detail}")]
    InvalidPush {
        /// The control with the entry.
        control: String,
        /// What it is to push.
        push: String,
        /// Specific validation failure.
        detail: &'static str,
    },
    /// A `carried_by` entry names neither a control nor a carrier of the manifest.
    #[error("control `{control}` is carried by unknown `{carrier}`")]
    UnknownCarrier {
        /// Child control identifier.
        control: String,
        /// Missing parent identifier.
        carrier: String,
    },
    /// A joint of a carrier follows something that is no flight control.
    #[error("carrier `{carrier}` follows `{channel}`; expected `pitch` or `roll`")]
    UnknownChannel {
        /// Carrier identifier.
        carrier: String,
        /// What the joint names.
        channel: String,
    },
    /// The `carried_by` graph contains a cycle.
    #[error("carried_by cycle involving control `{0}`")]
    CarrierCycle(String),
}
