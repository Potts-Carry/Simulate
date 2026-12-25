//! Where the words of a clearance meet the filed route.

use super::{
    FILED_BETWEEN, Notes, Way, continue_as_filed, is_procedure_name, point_name, route_from,
    route_to,
};

/// A route that a portion of a clearance goes into.
pub(super) struct Change {
    route: Vec<String>,
    /// Where the old portion starts and how long it is, when the text says so.
    old: Option<(usize, usize)>,
    /// The route is the filed one, and not one that the text gave.
    is_filed: bool,
}

impl Way<'_> {
    /// A clearance that names only procedures leaves the rest of the route as filed. It does not
    /// say so, and the pilot has to know.
    pub(super) fn keep_filed_way(&mut self, notes: &mut Notes) {
        if !self.has_way && !self.is_as_filed && !self.filed.is_empty() {
            self.join_filed("", notes);
            notes
                .remarks
                .push("No route given, so the rest is as filed".to_owned());
        }
    }

    pub(in super::super) fn join_filed(&mut self, said: &str, notes: &mut Notes) {
        // The route that a changed portion goes into already leads on.
        if self.is_as_filed || self.change.is_some() {
            return;
        }
        if self.filed.is_empty() {
            notes.unread.push(said.to_owned());
            return;
        }
        self.drop_destination();
        if let Some(point) = continue_as_filed(&mut self.words, &self.filed, self.data) {
            notes.remarks.push(format!(
                "{point} was not found on the filed route, so all of it follows"
            ));
        }
        self.is_as_filed = true;
    }

    /// The filed route goes on, from `point` when the text names it.
    pub(in super::super) fn join_rest(
        &mut self,
        point: Option<String>,
        said: &str,
        notes: &mut Notes,
    ) {
        if let Some(point) = point {
            if self.is_loadable && !self.has_route() {
                self.rejoin = Some(point);
                return;
            }
            self.end_at(&point);
        }
        self.join_filed(said, notes);
    }

    /// Makes the words end at `point`, which can be left out behind an airway.
    pub(super) fn end_at(&mut self, point: &str) {
        self.drop_destination();
        if !self.words.iter().any(|word| point_name(word) == point) {
            self.words.push(point.to_owned());
            self.has_way = true;
        }
    }

    /// The route is loaded from the message. A place that is not the destination is then where the
    /// loaded part ends, and no limit: DCIT 6.3.
    pub(in super::super) fn load_from_message(&mut self, ends_at: Option<String>) {
        self.is_loadable = true;
        self.rejoin = ends_at.or(self.rejoin.take());
    }

    pub(in super::super) fn open_join(&mut self, said: &str, notes: &mut Notes) {
        let meets_filed = self.last().is_none_or(|word| self.passes(word));
        if meets_filed && !self.filed.is_empty() {
            self.open_join = Some(self.words.clone());
            continue_as_filed(&mut self.words, &self.filed, self.data);
        } else {
            notes.unread.push(said.to_owned());
        }
    }

    /// Ends the part joined by `./.` at `word`. A word that the filed route does not pass leaves
    /// open how far to follow it, so the part is not taken.
    pub(super) fn close_join(&mut self, word: &str, notes: &mut Notes) -> bool {
        let Some(before) = self.open_join.take() else {
            return false;
        };
        if self.is_destination(word) {
            return false;
        }
        let start = before.len().saturating_sub(1);
        let joined = self.words.get(start..).unwrap_or_default();
        if let Some(flown) = route_to(joined, &point_name(word), self.data) {
            self.words.truncate(start);
            self.words.extend(flown);
            return true;
        }
        self.words = before;
        notes.unread.push(FILED_BETWEEN.to_owned());
        false
    }

    /// The flight leaves the filed route at `point` for the words to come.
    pub(in super::super) fn leave_at(&mut self, point: &str, said: &str, notes: &mut Notes) {
        if self
            .leaving
            .as_ref()
            .is_some_and(|(before, _)| before == said)
        {
            return;
        }
        match route_to(&self.filed, &point_name(point), self.data) {
            Some(flown) if self.words.is_empty() => {
                self.leaving = Some((said.to_owned(), flown));
            }
            _ => notes.unread.push(said.to_owned()),
        }
    }

    /// Puts what comes first in front of the words.
    pub(super) fn put_front(&mut self, notes: &mut Notes) {
        let front = match self.leaving.take() {
            Some((said, _)) if self.words.is_empty() => {
                notes.unread.push(said);
                return;
            }
            Some((_, flown)) => flown,
            None => core::mem::take(&mut self.front),
        };
        let names_departure = self.words.first().is_some_and(|w| is_procedure_name(w));
        if !names_departure {
            self.words = joined([front, core::mem::take(&mut self.words)]);
        }
    }

    /// `CLEARED DIRECT SMYRA` goes on along the filed route without saying so: JO 7110.65 4-2-5.
    pub(super) fn resume_behind_direct(&mut self, notes: &mut Notes) {
        let [direct, point] = self.words.as_slice() else {
            return;
        };
        let point = point_name(point);
        let rest = route_from(&self.filed, &point, self.data);
        if direct == "DCT" && rest.is_some_and(|rest| rest.len() > 1) {
            self.join_filed("", notes);
            notes.remarks.push(format!("As filed after {point}"));
        }
    }

    /// The words to come replace the portion `old`, or without it whatever lies between their ends.
    /// Returns false when the old portion is not found.
    pub(in super::super) fn start_change(&mut self, old: Option<&[String]>) -> bool {
        let is_filed = self.words.is_empty();
        let route = if is_filed { &self.filed } else { &self.words };
        let place = old.map(|old| {
            let start = route.windows(old.len().max(1)).position(|part| part == old);
            start.map(|start| (start, old.len()))
        });
        if route.is_empty() || place == Some(None) {
            return false;
        }
        self.change = Some(Change {
            route: route.clone(),
            old: place.flatten(),
            is_filed,
        });
        self.words.clear();
        self.has_way = true;
        true
    }

    pub(super) fn close_change(&mut self, notes: &mut Notes) {
        let Some(Change {
            route,
            old,
            is_filed,
        }) = self.change.take()
        else {
            return;
        };
        let portion = core::mem::take(&mut self.words);
        let (Some(first), Some(last)) = (portion.first(), portion.last()) else {
            if !is_filed {
                self.words = route;
            }
            return;
        };
        let (before, after) = if let Some((start, length)) = old {
            let after = route.get(start.saturating_add(length)..);
            (
                route.get(..start).unwrap_or_default().to_vec(),
                after.unwrap_or_default().to_vec(),
            )
        } else {
            let last = point_name(last);
            let procedures = || {
                let named = route.iter().take_while(|word| is_procedure_name(word));
                named.cloned().collect()
            };
            let before = route_to(&route, &point_name(first), self.data).unwrap_or_else(procedures);
            let after = route_from(&route, &last, self.data);
            if after.is_none() {
                notes.remarks.push(format!(
                    "{last} was not found on the filed route, so nothing follows it"
                ));
            }
            (before, after.unwrap_or_default())
        };
        self.words = joined([before, portion, after]);
    }
}

/// The parts as one route. A point where two of them meet counts once.
fn joined<const N: usize>(parts: [Vec<String>; N]) -> Vec<String> {
    let mut route: Vec<String> = Vec::new();
    for word in parts.into_iter().flatten() {
        let is_met = route
            .last()
            .is_some_and(|last| point_name(last) == point_name(&word));
        if !is_met {
            route.push(word);
        }
    }
    route
}
