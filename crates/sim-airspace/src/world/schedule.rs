//! FCFS by earliest feasible takeoff, then flight id. Candidate times are lower
//! bounds until both calendars agree. Booking another leg can only raise them.

use std::collections::{BTreeMap, VecDeque};

use super::Traffic;
use crate::{
    Booking, Error, Flight, PadClosure, Phase, Scenario, SimInstant, Slot, Vertiport, span,
};

/// Merged forbidden intervals. Adjacent intervals can be coalesced because
/// every operation has strictly positive duration.
#[derive(Default)]
struct Calendar(BTreeMap<SimInstant, SimInstant>);

impl Calendar {
    fn block(&mut self, mut start: SimInstant, mut end: SimInstant) {
        while let Some((&lo, &hi)) = self.0.range(..=end).next_back() {
            if hi < start {
                break;
            }
            start = start.min(lo);
            end = end.max(hi);
            self.0.remove(&lo);
        }
        self.0.insert(start, end);
    }

    fn first_free(&self, mut start: SimInstant, duration_s: u32) -> SimInstant {
        while let Some((_, &end)) = self.0.range(..start.advanced(span(duration_s))).next_back() {
            if end <= start {
                break;
            }
            start = end;
        }
        start
    }
}

#[derive(Default)]
struct Pads<'a> {
    busy: BTreeMap<String, Calendar>,
    blocked_prefix: BTreeMap<(&'a str, SimInstant, u32), usize>,
}

impl<'a> Pads<'a> {
    fn reserve(&mut self, booking: &Booking) {
        for slot in [&booking.departure, &booking.arrival] {
            self.busy
                .entry(slot.pad_id.clone())
                .or_default()
                .block(slot.start, slot.end);
        }
    }

    fn first_slot(
        &mut self,
        port: &'a Vertiport,
        at: SimInstant,
        duration_s: u32,
    ) -> Result<Slot, Error> {
        let free = |id: &String| {
            self.busy
                .get(id)
                .map_or(at, |cal| cal.first_free(at, duration_s))
        };
        // A pass only adds blocks. For the same port and interval, pads
        // already found busy can never become available during this pass.
        // Resume in id order, but reconsider every pad for a later interval.
        if port.pads.len() > 1 {
            let skip = self
                .blocked_prefix
                .entry((&port.id, at, duration_s))
                .or_default();
            for (index, id) in port.pads.iter().enumerate().skip(*skip) {
                if free(id) == at {
                    *skip = index;
                    return Ok(Slot {
                        pad_id: id.clone(),
                        start: at,
                        end: at.advanced(span(duration_s)),
                    });
                }
            }
            *skip = port.pads.len();
        }
        let (start, id) = port
            .pads
            .iter()
            .map(|id| (free(id), id))
            .min()
            .ok_or(Error::Invalid("empty vertiport"))?;
        Ok(Slot {
            pad_id: id.clone(),
            start,
            end: start.advanced(span(duration_s)),
        })
    }

    // If the destination is busy, hold on the ground and check the origin
    // again. Each failed probe skips at least one blocking interval.
    fn earliest(
        &mut self,
        mut at: SimInstant,
        leg: &Flight,
        ports: &BTreeMap<&str, &'a Vertiport>,
    ) -> Result<Booking, Error> {
        let from = ports
            .get(leg.origin.as_str())
            .ok_or(Error::Invalid("origin missing"))?;
        let to = ports
            .get(leg.destination.as_str())
            .ok_or(Error::Invalid("destination missing"))?;
        loop {
            let departure = self.first_slot(from, at, from.departure_s)?;
            let touchdown = departure.start.advanced(span(leg.duration_s));
            let arrival = self.first_slot(to, touchdown, to.arrival_s)?;
            if arrival.start == touchdown {
                return Ok(Booking { departure, arrival });
            }
            at = departure
                .start
                .advanced(arrival.start.duration_since(touchdown));
        }
    }
}

/// Identical requests form a FIFO in id order. Only each head competes for
/// the next slot, even for thousands of simultaneous requests on one route.
type Requests<'a> = BTreeMap<(SimInstant, &'a str), VecDeque<&'a Flight>>;

fn enqueue<'a>(queue: &mut Requests<'a>, at: SimInstant, group: VecDeque<&'a Flight>) {
    if let Some(leg) = group.front() {
        queue.insert((at, &leg.id), group);
    }
}

/// Allocate all ground requests around existing commitments and known closures.
pub(super) fn plan<'a>(
    spec: &Scenario,
    traffic: &BTreeMap<String, Traffic>,
    notices: impl Iterator<Item = &'a PadClosure>,
    now: SimInstant,
) -> Result<Vec<(String, Booking)>, Error> {
    let ports = spec.vertiports.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut pads = Pads::default();
    for notice in notices {
        pads.busy
            .entry(notice.pad_id.clone())
            .or_default()
            .block(notice.start, notice.end);
    }
    let mut groups = BTreeMap::new();
    for leg in &spec.flights {
        let state = traffic
            .get(&leg.id)
            .ok_or(Error::Invalid("missing flight"))?;
        if state.phase == Phase::Ground {
            let key = (
                now.max(state.ready_at),
                &leg.origin,
                &leg.destination,
                leg.duration_s,
            );
            groups
                .entry(key)
                .or_insert_with(VecDeque::new)
                .push_back(leg);
        } else if let Some(booking) = &state.booking {
            pads.reserve(booking);
        }
    }
    let mut queue = Requests::new();
    for ((at, ..), group) in groups {
        enqueue(&mut queue, at, group);
    }
    let mut result = Vec::new();
    while let Some(((bound, id), mut group)) = queue.pop_first() {
        let leg = group
            .front()
            .ok_or(Error::Invalid("empty scheduling group"))?;
        let booking = pads.earliest(bound, leg, &ports)?;
        let feasible = booking.departure.start;
        if feasible == bound {
            pads.reserve(&booking);
            result.push((id.to_owned(), booking));
            group.pop_front();
        }
        enqueue(&mut queue, feasible, group);
    }
    Ok(result)
}
