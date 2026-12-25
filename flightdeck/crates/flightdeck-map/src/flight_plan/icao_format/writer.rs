//! Turns the points of a route into the words of Field 15.

use crate::flight_plan::airway_leg::airway_between;
use crate::flight_plan::models::{FlightPlanWaypoint, LoadedProcedureSelection, UnreadRouteText};
use crate::flight_plan::procedure_points::{
    is_approach_point, is_arrival_point, is_departure_point,
};

use super::icao_point_text;

/// The words written so far, and the route they are written from.
pub(super) struct RouteWriter<'a> {
    points: &'a [&'a FlightPlanWaypoint],
    unread: &'a UnreadRouteText,
    departure: Option<&'a LoadedProcedureSelection>,
    arrival: Option<&'a LoadedProcedureSelection>,
    /// Place of the point that is the destination, which the route itself does not name.
    destination: Option<usize>,
    words: Vec<String>,
}

impl<'a> RouteWriter<'a> {
    pub(super) fn new(
        points: &'a [&'a FlightPlanWaypoint],
        unread: &'a UnreadRouteText,
        departure: Option<&'a LoadedProcedureSelection>,
        arrival: Option<&'a LoadedProcedureSelection>,
    ) -> Self {
        Self {
            points,
            unread,
            departure,
            arrival,
            destination: None,
            words: Vec::new(),
        }
    }

    /// Writes the route between its ends. An end that is a point is not part of it.
    pub(super) fn write(mut self, starts_at_point: bool, ends_at_point: bool) -> Vec<String> {
        if ends_at_point {
            self.destination = self.points.len().checked_sub(1);
        }
        self.write_unread(None);
        let mut idx = 0_usize;
        if starts_at_point && let Some(departure) = self.points.first() {
            self.write_changes(departure);
            self.write_unread_after(0..1);
            idx = 1;
        }
        while let Some(point) = self.points.get(idx).copied() {
            let next = if is_departure_point(point) {
                self.write_departure(idx, point)
            } else if let Some(airway) = self.airway_to(idx) {
                self.write_airway(idx, airway)
            } else if is_arrival_point(point) {
                self.write_arrival(idx, point)
            } else {
                if !is_approach_point(point) {
                    self.write_point(idx);
                }
                idx.wrapping_add(1)
            };
            self.write_unread_after(idx..next);
            idx = next;
        }
        self.words
    }

    /// Writes the name of a departure and the point where it ends.
    fn write_departure(&mut self, start: usize, first: &FlightPlanWaypoint) -> usize {
        let end = self.end_of_run(start, is_departure_point);
        self.write_procedure(self.departure, first, "SID ");
        self.write_point(end.saturating_sub(1));
        end
    }

    /// Writes the entry of an arrival and its name.
    fn write_arrival(&mut self, start: usize, first: &FlightPlanWaypoint) -> usize {
        let end = self.end_of_run(start, is_arrival_point);
        self.write_point(start);
        self.write_procedure(self.arrival, first, "STAR ");
        let last = end.saturating_sub(1);
        if last > start
            && self.destination != Some(last)
            && let Some(point) = self.points.get(last)
        {
            self.write_changes(point);
        }
        end
    }

    /// Writes an airway and the point where it ends. That is also any point with a change of its
    /// own, and the last one before the airway comes back to a point.
    fn write_airway(&mut self, start: usize, airway: &str) -> usize {
        let mut visited: Vec<&str> = start
            .checked_sub(1)
            .and_then(|i| self.points.get(i))
            .into_iter()
            .map(|entry| entry.ident.as_str())
            .collect();
        let mut last = start;
        while let Some(point) = self.points.get(last).copied() {
            visited.push(&point.ident);
            let next = last.wrapping_add(1);
            let goes_on = !is_arrival_point(point)
                && !has_change(point)
                && self.unread.words_after(Some(&point.id)).next().is_none()
                && self.airway_to(next) == Some(airway)
                && self
                    .points
                    .get(next)
                    .is_some_and(|p| !visited.contains(&p.ident.as_str()));
            if !goes_on {
                break;
            }
            last = next;
        }
        self.words.push(airway.to_owned());
        match self.points.get(last).copied() {
            Some(point) if is_arrival_point(point) => self.write_arrival(last, point),
            _ => {
                self.write_point(last);
                last.wrapping_add(1)
            }
        }
    }

    fn end_of_run(&self, start: usize, is_part: fn(&FlightPlanWaypoint) -> bool) -> usize {
        let run = self.points.iter().skip(start);
        start.wrapping_add(run.take_while(|point| is_part(point)).count())
    }

    fn airway_to(&self, idx: usize) -> Option<&'a str> {
        let previous = self.points.get(idx.checked_sub(1)?)?;
        airway_between(previous, self.points.get(idx)?)
    }

    fn write_procedure(
        &mut self,
        selection: Option<&LoadedProcedureSelection>,
        first: &FlightPlanWaypoint,
        badge: &str,
    ) {
        let tag = first.airway_or_procedure_tag.trim();
        let name = selection
            .map(|p| p.procedure_ident.trim())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| tag.strip_prefix(badge).unwrap_or(tag).trim());
        if !name.is_empty() {
            self.words.push(name.to_owned());
        }
    }

    /// Writes a point with the direct leg that leads to it and the changes that start there.
    fn write_point(&mut self, idx: usize) {
        let Some(point) = self.points.get(idx).copied() else {
            return;
        };
        if modifiers(point).any(is_direct) {
            self.words.push("DCT".to_owned());
        }
        if self.destination == Some(idx) {
            return;
        }
        let text = point_with_speed_and_level(point);
        if !text.is_empty() {
            self.words.push(text);
        }
        self.write_changes(point);
    }

    fn write_changes(&mut self, point: &FlightPlanWaypoint) {
        self.words.extend(changes_after(point).map(str::to_owned));
    }

    fn write_unread_after(&mut self, places: std::ops::Range<usize>) {
        for idx in places {
            if let Some(point) = self.points.get(idx).copied() {
                self.write_unread(Some(&point.id));
            }
        }
    }

    fn write_unread(&mut self, id: Option<&str>) {
        self.words
            .extend(self.unread.words_after(id).map(str::to_owned));
    }
}

fn modifiers(wp: &FlightPlanWaypoint) -> impl Iterator<Item = &str> {
    wp.route_modifier
        .as_deref()
        .unwrap_or_default()
        .split_whitespace()
}

fn is_direct(word: &str) -> bool {
    word.eq_ignore_ascii_case("DCT")
}

/// Words such as `VFR` and `STAY1/0030`, which Field 15 writes after the point where they start.
fn changes_after(wp: &FlightPlanWaypoint) -> impl Iterator<Item = &str> {
    modifiers(wp).filter(|word| !is_direct(word))
}

/// Whether the route text must name this point, because something changes there.
fn has_change(wp: &FlightPlanWaypoint) -> bool {
    let has_speed_level = wp
        .speed_level_change
        .as_deref()
        .is_some_and(|change| !change.trim().is_empty());
    has_speed_level || modifiers(wp).next().is_some()
}

fn point_with_speed_and_level(wp: &FlightPlanWaypoint) -> String {
    let base = icao_point_text(wp);
    let Some(change) = wp
        .speed_level_change
        .as_deref()
        .map(str::trim)
        .filter(|change| !change.is_empty())
    else {
        return base;
    };
    match change.strip_prefix("C/") {
        Some(climb) => format!("C/{base}/{climb}"),
        None => format!("{base}/{change}"),
    }
}
