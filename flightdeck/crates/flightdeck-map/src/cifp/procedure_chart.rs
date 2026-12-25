//! Which chart shows a procedure, and which procedure a chart shows.
//!
//! Publishers name a chart by its title, and for departures and arrivals also by the coded name with
//! a transition (`"BLZZR6.BLZZR"`, `"CAMRN.CAMRN5"`). Approaches have the title alone.

use serde::{Deserialize, Serialize};

use super::approach_name::ApproachName;

const APPROACH: u8 = 2;

/// A chart as its publisher lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartListing {
    /// Family of the procedures on the chart (`0 = SID`, `1 = STAR`, `2 = Approach`). `None` for a
    /// chart that shows no procedure, such as an airport diagram.
    #[serde(default)]
    pub kind: Option<u8>,
    /// Title (`"ILS OR LOC RWY 04L"`).
    pub title: String,
    /// Coded name the publisher gives, or empty.
    #[serde(default)]
    pub coded_ident: String,
}

/// A procedure as the navigation data names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodedProcedure {
    /// Procedure family (`0 = SID`, `1 = STAR`, `2 = Approach`).
    pub kind: u8,
    /// Coded name (`"I04L"`, `"BLZZR6"`).
    pub ident: String,
}

/// How far a chart is from the plain chart of a procedure; the least fits best.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Distance {
    /// The chart names the aid in another way.
    differs_in_aid: bool,
    /// The chart is a continuation, or for special minima only.
    is_special: bool,
    /// Place of the procedure in the title.
    place: usize,
}

/// Index of the chart in `charts` that shows `procedure`, all of one airport.
#[must_use]
pub fn chart_of_procedure(procedure: &CodedProcedure, charts: &[ChartListing]) -> Option<usize> {
    let name = approach_name(procedure);
    nearest(
        charts
            .iter()
            .map(|chart| distance(chart, &read(chart), procedure, name.as_ref())),
    )
}

/// Index of the procedure in `procedures` that `chart` shows, all of one airport.
#[must_use]
pub fn procedure_of_chart(chart: &ChartListing, procedures: &[CodedProcedure]) -> Option<usize> {
    let titled = read(chart);
    nearest(
        procedures.iter().map(|procedure| {
            distance(chart, &titled, procedure, approach_name(procedure).as_ref())
        }),
    )
}

fn nearest(distances: impl Iterator<Item = Option<Distance>>) -> Option<usize> {
    distances
        .enumerate()
        .filter_map(|(index, distance)| Some((distance?, index)))
        .min()
        .map(|(_, index)| index)
}

fn approach_name(procedure: &CodedProcedure) -> Option<ApproachName> {
    (procedure.kind == APPROACH)
        .then(|| ApproachName::from_code(&procedure.ident))
        .flatten()
}

fn read(chart: &ChartListing) -> Vec<ApproachName> {
    if chart.kind == Some(APPROACH) {
        ApproachName::from_chart_title(&chart.title)
    } else {
        Vec::new()
    }
}

fn distance(
    chart: &ChartListing,
    titled: &[ApproachName],
    procedure: &CodedProcedure,
    name: Option<&ApproachName>,
) -> Option<Distance> {
    if chart.kind != Some(procedure.kind) {
        return None;
    }
    let is_special = is_special(&chart.title);
    if has_code(&chart.coded_ident, &procedure.ident) {
        return Some(Distance {
            differs_in_aid: false,
            is_special,
            place: 0,
        });
    }
    let name = name?;
    titled
        .iter()
        .enumerate()
        .filter(|(_, titled)| titled.end == name.end && titled.aid.family() == name.aid.family())
        .map(|(place, titled)| Distance {
            differs_in_aid: titled.aid != name.aid,
            is_special,
            place,
        })
        .min()
}

/// Whether the publisher's code names the procedure, on either side of its transition.
fn has_code(coded: &str, ident: &str) -> bool {
    let same = |part: &str| {
        let letters = |text: &str| {
            text.chars()
                .filter(|c| *c != '-')
                .map(|c| c.to_ascii_uppercase())
                .collect::<String>()
        };
        !part.is_empty() && letters(part) == letters(ident)
    };
    coded.trim().split('.').any(same)
}

/// A later sheet of a chart (`", CONT.1"`), or the same approach for special minima (`"(CAT II)"`).
fn is_special(title: &str) -> bool {
    let title = title.to_ascii_uppercase();
    title.contains(", CONT.")
        || title
            .split_once(" RWY ")
            .is_some_and(|(_, runway)| runway.contains('('))
}

#[cfg(test)]
mod tests;
