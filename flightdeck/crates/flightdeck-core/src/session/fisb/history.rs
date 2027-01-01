//! The APDU clock does not order amendments. Remember which transmissions
//! have already been superseded, independently for text and geometry.
use super::FisBProductTime;
use std::collections::BTreeSet;

struct Version<T> {
    value: T,
    headers: BTreeSet<FisBProductTime>,
}

#[derive(Default)]
pub(super) struct Versions<T> {
    // The last entry is the current version.
    entries: Vec<Version<T>>,
}

impl<T: PartialEq> Versions<T> {
    pub(super) fn current(&self) -> Option<&T> {
        self.entries.last().map(|v| &v.value)
    }

    pub(super) fn replace(
        &mut self,
        header: FisBProductTime,
        value: T,
    ) -> Result<bool, &'static str> {
        if let Some(index) = self.entries.iter().position(|v| v.value == value) {
            let current = index + 1 == self.entries.len();
            let version = self.entries.get_mut(index).ok_or("Missing revision")?;
            if version.headers.contains(&header) {
                return if current {
                    Ok(false)
                } else {
                    Err("Superseded report")
                };
            }
            if version.headers.len() >= 4096 {
                return Err("Report header limit");
            }
            version.headers.insert(header);
            if !current {
                let restored = self.entries.swap_remove(index);
                self.entries.push(restored);
            }
            return Ok(!current);
        }
        if self.entries.len() >= 64 {
            return Err("Report revision limit");
        }
        self.entries.push(Version {
            value,
            headers: BTreeSet::from([header]),
        });
        Ok(true)
    }
}
