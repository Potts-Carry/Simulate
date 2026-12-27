//! The frame time of a map that counts its own frames, going on while the map stands still.

use std::time::Duration;

use web_time::Instant;

/// Time that every frame moves on by a set step at least, and by the time that really passed
/// if that was longer. The map measures the pause after a refused tile in it, so the pause
/// ends in time even if no frame is drawn meanwhile.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameClock {
    frame: Duration,
    drawn: Option<Instant>,
}

impl FrameClock {
    /// The time that a frame drawn right now would have at least.
    pub(crate) fn now(&self) -> Duration {
        self.at(Instant::now())
    }

    fn at(&self, wall: Instant) -> Duration {
        self.frame
            .saturating_add(self.drawn.map_or(Duration::ZERO, |drawn| {
                wall.saturating_duration_since(drawn)
            }))
    }

    /// Moves on to the next frame, by `least` or more, and returns its time.
    pub(crate) fn next_frame(&mut self, least: Duration) -> Duration {
        self.step(least, Instant::now())
    }

    fn step(&mut self, least: Duration, wall: Instant) -> Duration {
        self.frame = self.at(wall).max(self.frame.saturating_add(least));
        self.drawn = Some(wall);
        self.frame
    }
}

#[cfg(test)]
mod tests;
