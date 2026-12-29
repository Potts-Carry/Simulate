//! From the chosen products and areas to the published files that have to be on the device.

use std::collections::BTreeSet;

use great_circle::LatLon;
use serde::{Deserialize, Serialize};

use super::named::named_area;
use super::reach::{AreaBox, Reach};

/// A kind of data a pilot can keep, whoever publishes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Product {
    /// Charts for flying by sight.
    VfrCharts,
    /// Terminal area charts at twice the scale, around busy airports.
    TerminalCharts,
    /// Enroute charts for flying on instruments.
    IfrCharts,
    /// Approach plates and airport diagrams.
    Plates,
    /// Ground heights.
    Terrain,
}

impl Product {
    /// Every product, in the order to show them.
    pub const ALL: [Self; 5] = [
        Self::VfrCharts,
        Self::TerminalCharts,
        Self::IfrCharts,
        Self::Plates,
        Self::Terrain,
    ];

    /// Whether only the tiles of the area are taken out of a published file, not the whole of it.
    #[must_use]
    pub const fn is_cut_to_area(self) -> bool {
        matches!(self, Self::Terrain)
    }
}

/// Where data is wanted. Places are latitude and longitude in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Place {
    /// A part of the world, by its [`named_area`] identifier.
    Named {
        /// The identifier.
        area: String,
    },
    /// The surroundings of a place.
    Around {
        /// Its centre.
        centre: [f64; 2],
        /// How far it reaches.
        radius_nm: f64,
    },
    /// The corridor of a planned route.
    Route {
        /// The path, in the order it is flown.
        places: Vec<[f64; 2]>,
        /// Departure, destination and alternates.
        airports: Vec<[f64; 2]>,
    },
}

impl Place {
    /// The boxes of a named area; none for a place without a name, or with one this app does not know.
    pub(super) fn boxes(&self) -> Vec<AreaBox> {
        match self {
            Self::Named { area } => named_area(area).map_or_else(Vec::new, |area| area.boxes),
            Self::Around { .. } | Self::Route { .. } => Vec::new(),
        }
    }

    /// How far the place reaches; nowhere when it names an area this app does not know.
    #[must_use]
    pub fn reach(&self) -> Reach {
        let at = |[lat, lon]: &[f64; 2]| LatLon::new(*lat, *lon);
        match self {
            Self::Named { .. } => Reach::of_boxes(&self.boxes()),
            Self::Around { centre, radius_nm } => Reach::around(at(centre), *radius_nm),
            Self::Route { places, airports } => {
                let places: Vec<_> = places.iter().map(at).collect();
                let airports: Vec<_> = airports.iter().map(at).collect();
                Reach::along(&places, &airports)
            }
        }
    }
}

/// One entry of the list of areas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaChoice {
    /// Identifier of this entry.
    pub id: String,
    /// Where it is.
    pub place: Place,
    /// When it is no longer wanted, seconds since 1970; `None` for good.
    #[serde(default)]
    pub until_s: Option<f64>,
}

/// What the pilot chose.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OfflineChoice {
    /// The products, for every area alike.
    pub products: BTreeSet<Product>,
    /// The areas.
    pub areas: Vec<AreaChoice>,
    /// Keys of files that were chosen one by one and stay whatever the areas are.
    pub kept: BTreeSet<String>,
}

/// A file somebody publishes, in its current edition.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedFile {
    /// Its key on this device.
    pub key: String,
    /// What it holds.
    pub product: Product,
    /// Its size.
    pub bytes: u64,
    /// What it covers.
    pub boxes: Vec<AreaBox>,
    /// Postal codes of the states it covers, when the publisher names them.
    #[serde(default)]
    pub states: Vec<String>,
    /// Whether this edition is on the device.
    #[serde(default)]
    pub installed: bool,
    /// Whether it is on the device, in any edition, because an area brought it rather than the
    /// pilot's own choice of the file.
    #[serde(default)]
    pub came_with_area: bool,
}

impl PublishedFile {
    /// Whether the list says what the file covers, so that no area wanting it means something.
    fn says_where(&self) -> bool {
        self.boxes.iter().any(AreaBox::is_usable)
    }
}

/// A published file that is wanted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptFile {
    /// Its key.
    pub key: String,
    /// What it holds.
    pub product: Product,
    /// Identifiers of the areas it is wanted for; empty when only the pilot asks for it.
    pub areas: Vec<String>,
    /// Whether all of it is wanted, and not only the tiles of its areas.
    pub whole: bool,
    /// Whether it is on the device.
    pub installed: bool,
}

/// One product within one area.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductReport {
    /// The product.
    pub product: Product,
    /// Keys of the published files that cover the area; none when nobody publishes it there.
    pub keys: Vec<String>,
    /// Size of all of them, zero for a product that [is cut](Product::is_cut_to_area).
    pub bytes: u64,
    /// Size of those that are not on the device yet.
    pub missing_bytes: u64,
}

/// What one area needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaReport {
    /// Identifier of the area.
    pub id: String,
    /// Whether its time is over, so that it needs nothing.
    pub ended: bool,
    /// Whether it could be read. An area this app does not know still belongs to the pilot.
    pub known: bool,
    /// The chosen products.
    pub products: Vec<ProductReport>,
    /// Size of everything it needs.
    pub bytes: u64,
    /// Size of what is not on the device yet.
    pub missing_bytes: u64,
}

/// What has to be on the device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflinePlan {
    /// The wanted files.
    pub files: Vec<KeptFile>,
    /// The areas, in the order they were chosen.
    pub areas: Vec<AreaReport>,
    /// Keys of the files that came with an area and that nothing asks for any more.
    pub unneeded: Vec<String>,
    /// Size of the wanted files, each counted once.
    pub bytes: u64,
    /// Size of those that are not on the device yet.
    pub missing_bytes: u64,
}

/// Works out the files for a choice at the time `now_s`, seconds since 1970.
///
/// A file is wanted as long as one area or the pilot asks for it, so an area that ends takes
/// nothing from another. A file is called unneeded only when it came with an area and says what
/// it covers, and never while one of the areas cannot be read.
#[must_use]
pub fn plan_offline(
    choice: &OfflineChoice,
    published: &[PublishedFile],
    now_s: f64,
) -> OfflinePlan {
    let mut plan = OfflinePlan::default();
    let mut wanted_for: Vec<Vec<String>> = vec![Vec::new(); published.len()];
    for area in &choice.areas {
        let ended = area.until_s.is_some_and(|until| until < now_s);
        let covers = Covers::of(&area.place);
        let known = !covers.reach.is_empty();
        let mut report = AreaReport {
            id: area.id.clone(),
            ended,
            known,
            products: Vec::new(),
            bytes: 0,
            missing_bytes: 0,
        };
        if !ended && known {
            for product in &choice.products {
                let mut part = ProductReport::nothing(*product);
                for (file, areas) in published.iter().zip(&mut wanted_for) {
                    if file.product == *product && covers.touches(file) {
                        part.add(file);
                        areas.push(area.id.clone());
                    }
                }
                report.bytes = report.bytes.saturating_add(part.bytes);
                report.missing_bytes = report.missing_bytes.saturating_add(part.missing_bytes);
                report.products.push(part);
            }
        }
        plan.areas.push(report);
    }
    let all_known = plan.areas.iter().all(|area| area.known || area.ended);
    for (file, areas) in published.iter().zip(wanted_for) {
        let kept = choice.kept.contains(&file.key);
        if kept || !areas.is_empty() {
            plan.want(file, areas, kept || !file.product.is_cut_to_area());
        } else if all_known && file.came_with_area && file.says_where() {
            plan.unneeded.push(file.key.clone());
        }
    }
    plan
}

impl OfflinePlan {
    /// `whole`: a file chosen by itself is kept whole, also one that areas only take a part of.
    fn want(&mut self, file: &PublishedFile, areas: Vec<String>, whole: bool) {
        if whole {
            self.bytes = self.bytes.saturating_add(file.bytes);
            if !file.installed {
                self.missing_bytes = self.missing_bytes.saturating_add(file.bytes);
            }
        }
        self.files.push(KeptFile {
            key: file.key.clone(),
            product: file.product,
            areas,
            whole,
            installed: file.installed,
        });
    }
}

impl ProductReport {
    fn nothing(product: Product) -> Self {
        Self {
            product,
            keys: Vec::new(),
            bytes: 0,
            missing_bytes: 0,
        }
    }

    fn add(&mut self, file: &PublishedFile) {
        self.keys.push(file.key.clone());
        if self.product.is_cut_to_area() {
            return;
        }
        self.bytes = self.bytes.saturating_add(file.bytes);
        if !file.installed {
            self.missing_bytes = self.missing_bytes.saturating_add(file.bytes);
        }
    }
}

struct Covers {
    reach: Reach,
    states: Vec<&'static str>,
}

impl Covers {
    fn of(place: &Place) -> Self {
        let states = match place {
            Place::Named { area } => named_area(area).map(|area| area.states),
            Place::Around { .. } | Place::Route { .. } => None,
        };
        Self {
            reach: place.reach(),
            states: states.unwrap_or_default(),
        }
    }

    /// States are compared by name where both sides name them, which is exact; boxes of two
    /// neighbours overlap.
    fn touches(&self, file: &PublishedFile) -> bool {
        if !self.states.is_empty() && !file.states.is_empty() {
            return file
                .states
                .iter()
                .any(|state| self.states.contains(&state.as_str()));
        }
        file.boxes.iter().any(|area| self.reach.touches(area))
    }
}
