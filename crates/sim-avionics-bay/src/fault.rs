//! What an instructor can break.

/// A fault a set of avionics can have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// Its stable name in one word, as a command line gives it.
    pub id: String,
    /// What breaks, for a person to read.
    pub name: String,
    /// It is broken now.
    pub active: bool,
}
