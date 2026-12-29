//! Downloads the navigation data that typed route text is read with.
//!
//! Flightbag publishes it on a site that pages of other origins may read.

use flightdeck_map::published_navdata::{
    INDEX_PATH, PublishedEdition, PublishedFile, RouteNavdata,
};
use tracing::{info, warn};
use wasm_bindgen_futures::spawn_local;

use super::kept_files::{KeptFiles, fetch};
use crate::efb_plan::RouteData;
use crate::sky_rig::wall_clock_utc_s;

const SITE: &str = "https://sokolysystems.github.io/Flightbag/";
const CACHE_NAME: &str = "simulate-navdata-v1";

/// Downloads the edition that is in force into `data`, and calls `when_ended` after that.
pub fn load_route_data(data: RouteData, when_ended: impl FnOnce() + 'static) {
    spawn_local(async move {
        let loaded = load().await;
        match &loaded {
            Ok(navdata) => info!(
                cycle = navdata.cycle().map(|cycle| cycle.airac_code.as_str()),
                has_procedures = navdata.has_procedures(),
                "loaded the navigation data"
            ),
            Err(reason) => warn!(reason, "no navigation data"),
        }
        data.end(loaded);
        when_ended();
    });
}

/// Points and procedures belong together, so either all of the edition is loaded or nothing.
async fn load() -> Result<RouteNavdata, String> {
    // The index is always a new one. An old one would name a cycle that has ended.
    let index = fetch(&address(INDEX_PATH)).await?;
    let edition =
        PublishedEdition::in_force(&index, wall_clock_utc_s()).map_err(|err| err.to_string())?;
    let files = KeptFiles::open(CACHE_NAME).await;
    let get = async |file: &PublishedFile| {
        let check = |bytes| file.check(bytes).map_err(|err| err.to_string());
        files.read(&address(&file.path_and_query()), check).await
    };
    let points = get(&edition.points).await?;
    let procedures = match &edition.procedures {
        Some(file) => Some(get(file).await?),
        None => None,
    };
    let navdata = RouteNavdata::open(&points, procedures).map_err(|err| err.to_string())?;
    let current = [Some(&edition.points), edition.procedures.as_ref()];
    let current: Vec<String> = current
        .into_iter()
        .flatten()
        .map(|file| address(&file.path_and_query()))
        .collect();
    files.keep_only(&current).await;
    Ok(navdata)
}

fn address(path: &str) -> String {
    format!("{SITE}{path}")
}
