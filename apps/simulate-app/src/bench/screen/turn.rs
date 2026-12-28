//! Lets only so many cockpits be drawn at one time as fit in the memory of a GPU.
//!
//! Every test that draws has a device, a map and a ground of its own, and the test runner starts
//! one test per processor. Metal gives up a whole device when one resource finds no memory, so
//! that a test fails on whichever buffer it makes next.

use std::sync::{Condvar, Mutex, PoisonError};

mod tests;

/// The cockpits that the tests of this crate draw at one time.
pub(super) static COCKPITS: Turns = Turns::new(4);

/// Places for a limited number at one time.
pub(super) struct Turns {
    limit: usize,
    taken: Mutex<usize>,
    given_back: Condvar,
}

/// One of the places, given back when it is dropped.
pub(super) struct Turn<'a>(&'a Turns);

impl Turns {
    const fn new(limit: usize) -> Self {
        Self {
            limit,
            taken: Mutex::new(0),
            given_back: Condvar::new(),
        }
    }

    /// Waits for a place. A thread that holds one must not wait for another: all could.
    pub(super) fn take_blocking(&self) -> Turn<'_> {
        let taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        let mut taken = self
            .given_back
            .wait_while(taken, |taken| *taken >= self.limit)
            .unwrap_or_else(PoisonError::into_inner);
        *taken = taken.wrapping_add(1);
        Turn(self)
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let turns = self.0;
        let mut taken = turns.taken.lock().unwrap_or_else(PoisonError::into_inner);
        *taken = taken.saturating_sub(1);
        turns.given_back.notify_one();
    }
}
