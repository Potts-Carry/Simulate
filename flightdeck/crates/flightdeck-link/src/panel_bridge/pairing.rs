//! Which devices the pilot has let send flight plans: the ones that gave the code shown in the
//! simulator, until it ends.

use std::net::IpAddr;

/// Wrong codes that are taken before [`Pairing`] stops listening for a while.
pub const WRONG_CODES_TAKEN: u32 = 5;
/// How long no code is taken after [`WRONG_CODES_TAKEN`] wrong ones, milliseconds.
pub const PAUSE_MS: u64 = 60_000;

const CODES: u32 = 1_000_000;
const MAX_PAIRED: usize = 32;

/// The six figures that the simulator shows and a device has to give.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PairingCode(u32);

impl PairingCode {
    /// The code that belongs to `random`, which has to come from the system's random source.
    #[must_use]
    pub const fn from_random(random: u64) -> Self {
        Self((random % CODES as u64) as u32)
    }

    /// The code as it is shown: always six figures.
    #[must_use]
    pub fn figures(self) -> String {
        format!("{:06}", self.0)
    }

    fn is(self, offered: &str) -> bool {
        self.figures() == offered.trim()
    }
}

impl std::fmt::Debug for PairingCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PairingCode(..)")
    }
}

/// What came of a code that a device gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingAnswer {
    /// It was right, and the device is paired.
    Paired,
    /// It was wrong.
    Wrong,
    /// Too many were wrong, so none is looked at for now.
    Paused,
    /// The simulator has no code, so no device can be paired.
    Closed,
}

/// The paired devices, by their address.
#[derive(Debug)]
pub(super) struct Pairing {
    code: Option<PairingCode>,
    paired: Vec<IpAddr>,
    wrong: u32,
    paused_until_ms: Option<u64>,
    code_wanted: bool,
}

impl Pairing {
    pub(super) const fn new(code: Option<PairingCode>) -> Self {
        Self {
            code,
            paired: Vec::new(),
            wrong: 0,
            paused_until_ms: None,
            code_wanted: false,
        }
    }

    pub(super) fn is_paired(&self, device: IpAddr) -> bool {
        self.paired.contains(&device.to_canonical())
    }

    pub(super) const fn count(&self) -> usize {
        self.paired.len()
    }

    /// Notes that the crew of a device needs to see the code.
    pub(super) const fn want_code(&mut self) {
        self.code_wanted = true;
    }

    /// Whether a device has needed the code since this was last asked.
    pub(super) const fn take_code_wanted(&mut self) -> bool {
        std::mem::replace(&mut self.code_wanted, false)
    }

    /// Pairs `device` if `offered` is the code. The pause holds for all devices together, as
    /// one that guesses can have many addresses.
    pub(super) fn offer(&mut self, now_ms: u64, device: IpAddr, offered: &str) -> PairingAnswer {
        let Some(code) = self.code else {
            return PairingAnswer::Closed;
        };
        if self.paused_until_ms.is_some_and(|until| now_ms < until) {
            return PairingAnswer::Paused;
        }
        self.paused_until_ms = None;
        if !code.is(offered) {
            self.wrong = self.wrong.wrapping_add(1);
            if self.wrong >= WRONG_CODES_TAKEN {
                self.wrong = 0;
                self.paused_until_ms = Some(now_ms.saturating_add(PAUSE_MS));
            }
            return PairingAnswer::Wrong;
        }
        self.wrong = 0;
        let device = device.to_canonical();
        if !self.paired.contains(&device) {
            if self.paired.len() >= MAX_PAIRED {
                let _ = self.paired.drain(..1);
            }
            self.paired.push(device);
        }
        PairingAnswer::Paired
    }
}

#[cfg(test)]
mod tests;
