//! Parts of the world that can be chosen by name.

mod boxes;

use serde::Serialize;

use super::reach::AreaBox;
use boxes::{EUROPE, Row, UNITED_STATES, US_REGIONS};

/// A part of the world with a name.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedArea {
    /// Stable identifier, for example `us`, `us-northeast`, `us-nj` or `eu-de`.
    pub id: String,
    /// Name to show.
    pub title: String,
    /// Heading it is listed under.
    pub group: &'static str,
    /// Postal codes of the states it consists of; empty outside the United States.
    pub states: Vec<&'static str>,
    /// Boxes that enclose it.
    pub boxes: Vec<AreaBox>,
}

const US_GROUP: &str = "United States";
const EUROPE_GROUP: &str = "Europe";

/// The area of an identifier.
#[must_use]
pub fn named_area(id: &str) -> Option<NamedArea> {
    all().find(|area| area.id == id)
}

/// Areas whose name has a word that starts with `text`, or whose code is `text`, in the order to
/// show them. All of them when `text` is empty.
#[must_use]
pub fn find_areas(text: &str) -> Vec<NamedArea> {
    let wanted = text.trim().to_lowercase();
    all()
        .filter(|area| {
            let title = area.title.to_lowercase();
            wanted.is_empty()
                || title.starts_with(&wanted)
                || title.contains(&format!(" {wanted}"))
                || area.id.rsplit('-').next() == Some(wanted.as_str())
        })
        .collect()
}

fn all() -> impl Iterator<Item = NamedArea> {
    let country = std::iter::once(of_states("us", US_GROUP, UNITED_STATES.iter()));
    let regions = US_REGIONS.iter().map(|(id, title, codes)| {
        let members = UNITED_STATES
            .iter()
            .filter(|(code, ..)| codes.contains(code));
        of_states(&format!("us-{id}"), title, members)
    });
    let states = UNITED_STATES
        .iter()
        .map(|row| of_states(&id_of("us", row), row.1, std::iter::once(row)));
    let europe = EUROPE.iter().map(|row| NamedArea {
        id: id_of("eu", row),
        title: row.1.to_owned(),
        group: EUROPE_GROUP,
        states: Vec::new(),
        boxes: boxes_of(row),
    });
    country.chain(regions).chain(states).chain(europe)
}

fn of_states<'a>(id: &str, title: &str, rows: impl Iterator<Item = &'a Row>) -> NamedArea {
    let rows: Vec<_> = rows.collect();
    NamedArea {
        id: id.to_owned(),
        title: title.to_owned(),
        group: US_GROUP,
        states: rows.iter().map(|row| row.0).collect(),
        boxes: rows.iter().flat_map(|row| boxes_of(row)).collect(),
    }
}

fn id_of(group: &str, row: &Row) -> String {
    format!("{group}-{}", row.0.to_lowercase())
}

fn boxes_of(row: &Row) -> Vec<AreaBox> {
    row.2.iter().copied().map(AreaBox::from).collect()
}
