//! Reads the name of a departure or an arrival in route text, and flies the route along it.

use serde::{Deserialize, Serialize};

use crate::flight_plan::{FlightPlanWaypoint, WaypointKind, remove_arrival, remove_departure};

use super::assemble::apply_partial_slices;
use super::models::{AssembleProcedureRequest, CifpProcedureSummary, CifpTransitionSummary};
use super::parser::CifpDatabase;
use super::splice::{join_arrival, join_departure};

/// Procedure family of a departure.
const SID: u8 = 0;
/// Procedure family of an arrival.
const STAR: u8 = 1;
/// Phase of a part that depends on the runway.
const RUNWAY: u8 = 0;
/// Phase of the part that every flight on the procedure has in common.
const COMMON: u8 = 1;
/// Phase of a transition between the common part and the airways.
const ENROUTE: u8 = 2;

/// One word of a route that may name a procedure, with the route around it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteProcedureRequest {
    /// The route up to the word.
    pub waypoints: Vec<FlightPlanWaypoint>,
    /// The word itself.
    pub word: String,
    /// The words after it, as they are written.
    #[serde(default)]
    pub next_words: Vec<String>,
    /// Departure of the flight, when the route may not have it.
    #[serde(default)]
    pub departure: Option<String>,
    /// Destination of the flight, when the words may not have it.
    #[serde(default)]
    pub destination: Option<String>,
}

/// A route along the procedure that a word named.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RouteProcedure {
    /// The route up to the word and along the procedure.
    pub waypoints: Vec<FlightPlanWaypoint>,
    /// The procedure as a pilot names it, such as `STAR JAIKE4`.
    pub title: String,
    /// How many of the next words the procedure has used up. The last of them is the last point of
    /// the route here.
    pub words_used: usize,
    /// Badge of the next point when radar vectors lead there from the departure.
    pub next_point_tag: Option<String>,
}

impl CifpDatabase {
    /// Follows the departure or the arrival that `request.word` names, or returns `None` when it
    /// names neither at the airports of this flight.
    #[must_use]
    pub fn follow_route_procedure(
        &self,
        request: &RouteProcedureRequest,
    ) -> Option<RouteProcedure> {
        self.follow_departure(request)
            .or_else(|| self.follow_arrival(request))
    }

    /// A departure belongs to the airport right before it, or else to the first one of the route.
    /// One that may lead to several points is not followed before the next point is known.
    fn follow_departure(&self, request: &RouteProcedureRequest) -> Option<RouteProcedure> {
        let mut route = request.waypoints.clone();
        let is_airport = |w: &FlightPlanWaypoint| w.kind == WaypointKind::Airport;
        let end = route.len().checked_sub(1);
        let candidates = [
            end.filter(|&i| route.get(i).is_some_and(is_airport)),
            route.iter().position(is_airport),
        ];
        let at_airport = candidates.into_iter().flatten().find_map(|place| {
            let airport = &route.get(place)?.ident;
            let procedure = self.procedure_named(&request.word, airport, SID)?;
            Some((procedure, place.wrapping_add(1)))
        });
        let (procedure, start) = at_airport.or_else(|| {
            let airport = request.departure.as_deref()?;
            Some((self.procedure_named(&request.word, airport, SID)?, 0))
        })?;
        if start < route.len() {
            remove_departure(&mut route);
        }

        let (next, words) = match route.get(start) {
            Some(point) => (Some(point.ident.clone()), 0),
            None => next_point(&request.next_words),
        };
        let airway = next.clone().filter(|name| {
            start == route.len()
                && words < request.next_words.len()
                && self.lookup_airway(name).is_some()
        });
        let next = next.filter(|_| airway.is_none());
        let legs = self.legs_meeting(&procedure, next.as_deref());
        if next.is_none() && (legs.is_empty() || has_transitions(&procedure)) {
            return None;
        }
        if let (Some(airway), Some(last)) = (&airway, legs.last())
            && !self.airway_passes(airway, &last.ident)
        {
            return None;
        }
        // Nothing would show the departure on its way to an airport.
        if legs.is_empty() && route.get(start).is_some_and(is_airport) {
            return None;
        }
        let ends_at_next = legs.last().is_some_and(|last| {
            next.as_deref()
                .is_some_and(|n| last.ident.eq_ignore_ascii_case(n))
        });
        let words_used = if ends_at_next { words } else { 0 };
        let badge = procedure.short_badge;
        let next_point_tag =
            (words_used == 0 && start == route.len() && next.is_some()).then(|| badge.clone());
        if !ends_at_next && let Some(point) = route.get_mut(start).filter(|w| !is_airport(w)) {
            point.airway_or_procedure_tag.clone_from(&badge);
            point.joins_procedure = true;
        }
        join_departure(&mut route, start, &badge, legs);
        Some(RouteProcedure {
            waypoints: route,
            title: badge,
            words_used,
            next_point_tag,
        })
    }

    /// An arrival belongs to the destination, which stands after it. The words are searched from the
    /// end, because a route may also name an airport that it only flies over. An arrival that is
    /// added to a complete route goes in before the destination.
    fn follow_arrival(&self, request: &RouteProcedureRequest) -> Option<RouteProcedure> {
        let mut route = request.waypoints.clone();
        remove_arrival(&mut route);
        let named_at = |airport: &str| self.procedure_named(&request.word, airport, STAR);
        let ahead = request
            .destination
            .as_deref()
            .into_iter()
            .chain(
                request
                    .next_words
                    .iter()
                    .rev()
                    .filter_map(|w| point_name(w)),
            )
            .find_map(named_at);
        let (procedure, start) = match ahead {
            Some(procedure) => (procedure, route.len()),
            None => {
                let end = route.len().checked_sub(1).filter(|&i| i > 0)?;
                let destination = route.get(end).filter(|w| w.kind == WaypointKind::Airport)?;
                (named_at(&destination.ident)?, end)
            }
        };

        let previous = start.checked_sub(1).and_then(|i| route.get(i));
        let legs = self.legs_meeting(&procedure, previous.map(|w| w.ident.as_str()));
        if legs.is_empty() {
            return None;
        }
        join_arrival(&mut route, start, &procedure.short_badge, legs);
        Some(RouteProcedure {
            waypoints: route,
            title: procedure.short_badge,
            words_used: 0,
            next_point_tag: None,
        })
    }

    fn procedure_named(&self, word: &str, airport: &str, kind: u8) -> Option<CifpProcedureSummary> {
        self.procedures_for_airport(airport, Some(kind))
            .into_iter()
            .find(|p| p.procedure_ident.eq_ignore_ascii_case(word.trim()))
    }

    /// The points of a departure up to `point`, or of an arrival from there on. All of them when the
    /// procedure does not have that point.
    fn legs_meeting(
        &self,
        procedure: &CifpProcedureSummary,
        point: Option<&str>,
    ) -> Vec<FlightPlanWaypoint> {
        let transition = point.and_then(|p| self.transition_through(procedure, p));
        let mut legs = self.assembled_legs(procedure, None, transition);
        if legs.is_empty() && !has_transitions(procedure) {
            legs = self.legs_of_every_runway(procedure);
        }
        let (entry, exit) = if procedure.kind == SID {
            (None, point)
        } else {
            (point, None)
        };
        apply_partial_slices(&mut legs, entry, exit);
        legs
    }

    /// The transition that it takes to pass `point`, if it takes one.
    ///
    /// The transition of that name comes first, then the common part, then any other transition.
    fn transition_through(&self, procedure: &CifpProcedureSummary, point: &str) -> Option<String> {
        let mut enroute = procedure.transitions.iter().filter(|t| t.phase == ENROUTE);
        let passes = |t: &CifpTransitionSummary| {
            self.legs_for_transition(t.first_leg_index, t.leg_count)
                .iter()
                .any(|leg| leg.has_coordinates && leg.fix_ident.eq_ignore_ascii_case(point))
        };
        if let Some(named) = enroute
            .clone()
            .find(|t| t.ident.eq_ignore_ascii_case(point))
        {
            return Some(named.ident.clone());
        }
        let mut common = procedure.transitions.iter().filter(|t| t.phase == COMMON);
        if common.any(passes) {
            return None;
        }
        enroute.find(|t| passes(t)).map(|t| t.ident.clone())
    }

    /// What the parts for all runways share, next to the airways. The route text does not say which
    /// runway is in use.
    fn legs_of_every_runway(&self, procedure: &CifpProcedureSummary) -> Vec<FlightPlanWaypoint> {
        let mut runways = procedure
            .transitions
            .iter()
            .filter(|t| t.phase == RUNWAY)
            .map(|t| self.assembled_legs(procedure, Some(t.ident.clone()), None));
        let mut shared = runways.next().unwrap_or_default();
        for legs in runways {
            let is_same = |(a, b): &(&FlightPlanWaypoint, &FlightPlanWaypoint)| a.ident == b.ident;
            if procedure.kind == SID {
                let same = shared.iter().rev().zip(legs.iter().rev());
                let count = same.take_while(is_same).count();
                shared.drain(..shared.len().saturating_sub(count));
            } else {
                let count = shared.iter().zip(&legs).take_while(is_same).count();
                shared.truncate(count);
            }
        }
        shared
    }

    fn assembled_legs(
        &self,
        procedure: &CifpProcedureSummary,
        runway: Option<String>,
        transition: Option<String>,
    ) -> Vec<FlightPlanWaypoint> {
        self.assemble_procedure(&AssembleProcedureRequest {
            airport_ident: procedure.airport_ident.clone(),
            kind: procedure.kind,
            procedure_ident: procedure.procedure_ident.clone(),
            runway_transition_ident: runway,
            enroute_or_feeder_transition_ident: transition,
            is_vectors_to_final: false,
            partial_start_fix_ident: None,
            partial_exit_fix_ident: None,
            include_missed_approach: false,
        })
        .map(|assembled| assembled.waypoints)
        .unwrap_or_default()
    }
}

/// Whether the procedure joins the airways at more than one point.
fn has_transitions(procedure: &CifpProcedureSummary) -> bool {
    procedure.transitions.iter().any(|t| t.phase == ENROUTE)
}

/// The first point that the words name, and how many words it takes to name it.
fn next_point(words: &[String]) -> (Option<String>, usize) {
    words
        .iter()
        .enumerate()
        .find(|(_, word)| !word.trim().eq_ignore_ascii_case("DCT"))
        .map_or((None, 0), |(i, word)| {
            (point_name(word).map(str::to_owned), i.wrapping_add(1))
        })
}

/// The name in a word such as `MXE/N0150A095` or `C/MXE/M082F290F350`.
fn point_name(word: &str) -> Option<&str> {
    let word = word.trim();
    word.strip_prefix("C/")
        .unwrap_or(word)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .filter(|name| !name.is_empty())
}
