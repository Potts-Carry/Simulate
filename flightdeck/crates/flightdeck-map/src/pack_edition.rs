//! Which pack of one product and cycle is used, and whether a listed one replaces it.
//!
//! A published pack stays as it is for its whole cycle, with two exceptions. When it was compiled
//! wrongly, the publisher replaces it under a correction number that rises within the cycle; no
//! number counts as 0. When the authority posts its own data again, the publisher replaces it
//! under the same number. An app reads several lists, and some of them can be old, so a digest
//! that differs does not say which of two packs is the newer one: the number does, and between
//! equal numbers only a list that was fetched from the publisher just now.

use serde::{Deserialize, Serialize};

/// A pack of the cycle that is on this device and can be read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InstalledPack {
    /// SHA-256 digests of the published packs this one stands for: its own, and that of the
    /// archive it was rebuilt from. Empty when they are not known.
    pub sha256: Vec<String>,
    /// Number of the correction it was published under.
    pub correction: u32,
    /// Whether it is the whole archive, not only tiles kept from the network.
    pub complete: bool,
    /// Whether it holds radio frequencies, for a pack that may lack them.
    pub communications: bool,
    /// Whether it came with the app.
    pub bundled: bool,
    /// Where it is, to decide between packs that are otherwise alike.
    pub path: String,
}

/// A pack of the cycle that a list offers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ListedPack {
    /// SHA-256 digest of the pack.
    pub sha256: String,
    /// Number of the correction it was published under.
    pub correction: u32,
    /// Whether the list was fetched from the publisher just now, and is not a fixed or kept copy.
    pub live: bool,
}

/// What to do with the packs of one product and cycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackChoice {
    /// Place of the installed pack to use; `None` when there is none.
    pub installed: Option<usize>,
    /// Place of the listed pack to fetch; `None` when what is installed stays.
    pub fetch: Option<usize>,
    /// Whether the lists disagree under one number: two live entries differ, of which the first
    /// counts, or only a copy offers another pack than the installed one, which then stays.
    /// Two copies could otherwise replace each other's pack for ever.
    pub conflict: bool,
}

/// Decides between the packs of one product and cycle. The highest correction is the valid pack,
/// wherever it was listed, and a pack is never replaced by one with a lower number.
#[must_use]
pub fn choose_pack(installed: &[InstalledPack], listed: &[ListedPack]) -> PackChoice {
    let (fetch, conflict) = pack_to_fetch(installed, listed);
    PackChoice {
        installed: pack_to_use(installed),
        fetch,
        conflict,
    }
}

fn pack_to_use(installed: &[InstalledPack]) -> Option<usize> {
    installed
        .iter()
        .enumerate()
        .min_by_key(|(_, pack)| {
            (
                !pack.complete,
                std::cmp::Reverse(pack.correction),
                !pack.communications,
                pack.bundled,
                pack.path.as_str(),
            )
        })
        .map(|(place, _)| place)
}

fn pack_to_fetch(installed: &[InstalledPack], listed: &[ListedPack]) -> (Option<usize>, bool) {
    let Some(number) = listed.iter().map(|pack| pack.correction).max() else {
        return (None, false);
    };
    let mut newest = listed
        .iter()
        .enumerate()
        .filter(|(_, pack)| pack.correction == number);
    let mut live = newest.clone().filter(|(_, pack)| pack.live);
    let first_live = live.next();
    let Some((place, offered)) = first_live.or_else(|| newest.next()) else {
        return (None, false);
    };
    let disagree = live.any(|(_, pack)| !pack.sha256.eq_ignore_ascii_case(&offered.sha256));
    let whole = || installed.iter().filter(|pack| pack.complete);
    let here = whole().map(|pack| pack.correction).max();
    if here.is_none_or(|here| number > here) {
        return (Some(place), disagree);
    }
    if here > Some(number) {
        return (None, false);
    }
    let mut alike = whole().filter(|pack| pack.correction == number);
    if alike.clone().any(|pack| holds(pack, &offered.sha256)) {
        return (None, disagree);
    }
    if offered.live {
        return (Some(place), disagree);
    }
    (None, alike.any(|pack| !pack.sha256.is_empty()))
}

fn holds(pack: &InstalledPack, sha256: &str) -> bool {
    pack.sha256
        .iter()
        .any(|digest| digest.eq_ignore_ascii_case(sha256))
}

#[cfg(test)]
mod tests;
