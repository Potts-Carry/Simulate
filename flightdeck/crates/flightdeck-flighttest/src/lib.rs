//! Passive, offline evaluation of Connext flight recordings.
mod attitude;
mod catalog;
mod evaluate;
use evaluate::analyse;
mod inventory;
mod markdown;
mod navigation;
mod panel;
mod pilot;
mod position;
mod pressure;
mod reader;
mod redaction;
mod routes;
mod session;
pub use session::Step;
mod weather;
pub use catalog::{Entry, Range, Report, Test, Verdict};
pub use reader::{Flight, Gap};
pub use redaction::redact;
use std::{io, path::Path};

/// Run the embedded programme. Empty input lists questions in their initial states.
/// # Errors
/// Returns an error for invalid references or internal limits. Damaged inputs are listed individually.
pub fn report(paths: &[&Path], reference: Option<&Path>) -> io::Result<Report> {
    analyse(paths, reference, false, || false)
}

/// Evaluate the last synchronized manifest of an active postflight recording.
/// # Errors
/// Returns an error if an internal limit is exceeded. Unreadable checkpoints are listed as excluded.
pub fn checkpoint(path: &Path) -> io::Result<Report> {
    recordings(&[path], true, || false)
}

/// Analyse saved flights and optionally an active checkpoint as the first path.
/// Both verification and evaluation stop cooperatively on cancellation.
/// # Errors
/// Returns an error on interruption, invalid input or resource limits.
pub fn recordings(
    paths: &[&Path],
    active: bool,
    cancelled: impl Fn() -> bool,
) -> io::Result<Report> {
    analyse(paths, None, active, cancelled)
}
