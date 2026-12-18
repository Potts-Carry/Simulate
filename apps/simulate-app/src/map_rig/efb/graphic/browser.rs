//! Same-origin FAA transport. No aircraft coordinates, route or authentication are sent.

use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

use flightdeck_map::airspace::tfr::{INDEX_PATH, TfrCatalog};
use futures_util::{StreamExt, stream};
use reqwest::Client;

const CACHE: &str = "flightdeck.faa-graphic-tfr.v1";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub(super) fn cached() -> Option<TfrCatalog> {
    let data = storage()?.get_item(CACHE).ok()??;
    serde_json::from_str(&data).ok()
}

pub(super) fn request(cache: Arc<TfrCatalog>, now: i64) -> mpsc::Receiver<TfrCatalog> {
    let (tx, rx) = mpsc::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let Some(catalog) = download(&cache, now).await else {
            tracing::warn!("FAA graphic index unavailable. Check the EFB relay and NOTAMs");
            return;
        };
        if let (Some(store), Ok(data)) = (storage(), serde_json::to_string(&catalog)) {
            store.set_item(CACHE, &data).ok();
        }
        tx.send(catalog).ok();
    });
    rx
}

async fn download(cache: &TfrCatalog, now: i64) -> Option<TfrCatalog> {
    let origin = web_sys::window()?.location().origin().ok()?;
    let client = Client::builder().build().ok()?;
    let index = get(&client, &origin, INDEX_PATH).await?;
    let mut catalog = cache.reconcile(&index, now).ok()?;
    let mut downloads = stream::iter(catalog.pending())
        .map(|request| {
            let fetch = get(&client, &origin, request.path);
            async move { (request.id, fetch.await) }
        })
        .buffer_unordered(4);
    while let Some((id, xml)) = downloads.next().await {
        if !xml.is_some_and(|xml| catalog.supply(&id, &xml)) {
            tracing::warn!(%id, "FAA graphic detail unavailable");
        }
    }
    Some(catalog)
}

async fn get(client: &Client, origin: &str, path: impl AsRef<str>) -> Option<String> {
    let response = client
        .get(format!("{origin}{}", path.as_ref()))
        .fetch_credentials_omit()
        .fetch_cache_no_store()
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .ok()?;
    const LIMIT: usize = 2_000_000;
    if response.status().as_u16() != 200
        || response.content_length().is_some_and(|n| n > LIMIT as u64)
    {
        return None;
    }
    let data = response.bytes().await.ok()?;
    if data.len() > LIMIT || data.contains(&0) {
        return None;
    }
    std::str::from_utf8(&data).ok().map(str::to_owned)
}
