//! Inspect current FAA graphics and NASR sectors with the same geometry as the iPad.

use std::sync::{Arc, mpsc};

use flightdeck_map::airspace::{pmtiles::decode_mvt_airspace_features, query::AirspacePoint};
use maplibre::io::{resource_loader::SharedLoader, source_client::HttpClient};

use super::{
    EfbMapSurface,
    style::{GRAPHIC_TFR_SOURCE, INSPECTED_SOURCE},
};
use crate::{MapAdapterError, SceneryEndpoints};
use flightdeck_map::airspace::tfr::{TfrCatalog, TfrOverlay};

const EMPTY: &str = r#"{"type":"FeatureCollection","features":[]}"#;

#[derive(Clone)]
struct Archive {
    template: String,
    min_zoom: u8,
    max_zoom: u8,
}

impl Archive {
    async fn outlines(&self, loader: &SharedLoader, point: AirspacePoint) -> Vec<String> {
        for (z, x, y) in point.tiles(self.min_zoom, self.max_zoom) {
            let url = self
                .template
                .replace("{z}", &z.to_string())
                .replace("{x}", &x.to_string())
                .replace("{y}", &y.to_string());
            let bytes = match loader.fetch(&url).await {
                Ok(bytes) => bytes,
                Err(error) if error.is_not_found() => continue,
                Err(error) => {
                    tracing::warn!(z, x, y, ?error, "Could not fetch the NASR inspection tile");
                    break;
                }
            };
            let features = match decode_mvt_airspace_features(&bytes, z, x, y) {
                Ok(features) if features.is_empty() => continue,
                Ok(features) => features,
                Err(error) => {
                    tracing::warn!(z, x, y, %error, "Invalid NASR inspection tile");
                    break;
                }
            };
            return point
                .nasr_hits(&features)
                .into_iter()
                .filter(|hit| !hit.is_enroute_blanket && hit.class_code != "G")
                .map(|hit| hit.outline_geojson)
                .collect();
        }
        Vec::new()
    }
}

enum Pending {
    Clear,
    Ready([f64; 2]),
    Reading([f64; 2], mpsc::Receiver<Vec<String>>),
}

struct Graphics {
    catalog: Arc<TfrCatalog>,
    utc: i64,
    stale: bool,
    geojson: String,
}

impl Graphics {
    fn outlines(&self, [lat, lon]: [f64; 2]) -> Vec<String> {
        self.catalog
            .hits_at(self.utc, self.stale, lat, lon)
            .into_iter()
            .map(|hit| hit.outline_geojson)
            .collect()
    }
}

pub(super) struct Inspection {
    archive: Option<Archive>,
    pending: Option<Pending>,
    displayed: Option<Arc<str>>,
    graphic_selected: bool,
    graphics: Option<Graphics>,
    elevated_rims: Option<bool>,
}

impl Archive {
    fn new(endpoints: &SceneryEndpoints) -> Option<Self> {
        let source = endpoints.nasr_airspace.as_ref()?;
        let template = source
            .get("tiles")?
            .as_array()?
            .first()?
            .as_str()?
            .to_owned();
        let zoom = |key: &str| u8::try_from(source.get(key)?.as_u64()?).ok();
        Some(Self {
            template,
            min_zoom: zoom("minzoom")?,
            max_zoom: zoom("maxzoom")?,
        })
    }
}

impl Inspection {
    pub(super) fn new(endpoints: &SceneryEndpoints) -> Self {
        Self {
            archive: Archive::new(endpoints),
            pending: None,
            displayed: None,
            graphic_selected: false,
            graphics: None,
            elevated_rims: None,
        }
    }

    pub(super) fn set_nasr_visibility(&mut self, enabled: bool) {
        if !enabled && !self.graphic_selected {
            self.pending = Some(Pending::Clear);
        }
    }

    fn update(&mut self, graphics: Graphics) {
        // Keep an unrelated selection when the national index changes. A selected
        // notice may no longer exist or have a different status at this UTC boundary.
        if self.graphic_selected
            && self.pending.is_none()
            && self
                .graphics
                .as_ref()
                .is_some_and(|old| old.geojson != graphics.geojson)
        {
            self.pending = Some(Pending::Clear);
        }
        self.graphics = Some(graphics);
    }

    fn poll(&mut self) -> Option<Arc<str>> {
        let (location, sectors) = match self.pending.as_ref()? {
            Pending::Clear => (None, Vec::new()),
            Pending::Ready(at) => (Some(*at), Vec::new()),
            Pending::Reading(at, rx) => match rx.try_recv() {
                Ok(outlines) => (Some(*at), outlines),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => (Some(*at), Vec::new()),
            },
        };
        self.pending = None;
        let mut outlines = location
            .zip(self.graphics.as_ref())
            .map_or_else(Vec::new, |(at, graphics)| graphics.outlines(at));
        let graphics = outlines.len();
        outlines.extend(sectors);
        let picked = next_outline(self.displayed.as_deref(), &outlines);
        self.graphic_selected = picked.is_some_and(|index| index < graphics);
        let picked = picked
            .and_then(|index| outlines.get(index))
            .map(|s| Arc::<str>::from(s.as_str()));
        if self.displayed == picked {
            return None;
        }
        self.displayed.clone_from(&picked);
        Some(picked.unwrap_or_else(|| Arc::from(EMPTY)))
    }
}

// A second tap on a stacked sector advances to the next distinct band, then clears.
fn next_outline(current: Option<&str>, outlines: &[String]) -> Option<usize> {
    let next = current
        .and_then(|active| outlines.iter().position(|s| s == active))
        .map_or(0, |i| i.saturating_add(1));
    (next < outlines.len()).then_some(next)
}

impl EfbMapSurface {
    /// Resolve the FAA graphic snapshot and inspection against the same UTC instant.
    pub fn set_graphic_tfrs(
        &mut self,
        catalog: Arc<TfrCatalog>,
        utc: i64,
        stale: bool,
    ) -> Result<TfrOverlay, MapAdapterError> {
        let overlay = catalog.overlay(utc, stale);
        if self
            .inspection
            .graphics
            .as_ref()
            .is_none_or(|old| old.geojson != overlay.geojson)
        {
            self.set_geojson(GRAPHIC_TFR_SOURCE, &overlay.geojson)?;
        }
        self.inspection.update(Graphics {
            catalog,
            utc,
            stale,
            geojson: overlay.geojson.clone(),
        });
        Ok(overlay)
    }

    /// Inspect a chart position. Graphic TFRs remain inspectable without an offline NASR pack.
    pub fn request_airspace_inspection(&mut self, location: Option<[f64; 2]>) {
        let state = &mut self.inspection;
        let Some((at, point)) = location
            .and_then(|at @ [lat, lon]| AirspacePoint::new(lat, lon).map(|point| (at, point)))
        else {
            state.pending = Some(Pending::Clear);
            return;
        };
        let archive = state.archive.clone().filter(|_| self.layers.airspace);
        let (Some(archive), Some(loader)) =
            (archive, self.runtime.shared_assets().loader().cloned())
        else {
            state.pending = Some(Pending::Ready(at));
            return;
        };
        // Replacing the receiver prevents a slower request from restoring an obsolete selection.
        let (tx, rx) = mpsc::channel();
        state.pending = Some(Pending::Reading(at, rx));
        let read = async move {
            tx.send(archive.outlines(&loader, point).await).ok();
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(read);
        #[cfg(not(target_arch = "wasm32"))]
        self.runtime.spawn_detached(read);
    }

    /// Applies completed chart queries and the iPad's plan-view rim policy.
    pub fn poll_airspace_inspection(&mut self) -> Result<bool, MapAdapterError> {
        let elevated = self.camera().spec().pitch_deg >= 8.;
        let changed = self.inspection.elevated_rims != Some(elevated);
        if changed {
            for layer in [
                "graphic-tfr-upper",
                "graphic-tfr-upper-scheduled",
                "inspected-airspace-rim-ceiling",
            ] {
                let visibility = if elevated { "visible" } else { "none" };
                self.mutate(layer, |style| {
                    style.set_layout_property(layer, "visibility", serde_json::json!(visibility))
                })?;
            }
            self.inspection.elevated_rims = Some(elevated);
        }
        let Some(geojson) = self.inspection.poll() else {
            return Ok(changed);
        };
        self.set_geojson(INSPECTED_SOURCE, &geojson)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
