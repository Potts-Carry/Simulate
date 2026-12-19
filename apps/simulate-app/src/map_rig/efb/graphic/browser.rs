//! Same-origin FAA transport & `CacheStore` `localStorage` persistence for WASM.
//! No aircraft coordinates, route or authentication are sent.

use std::{
    collections::BTreeMap,
    sync::{Arc, mpsc},
    time::Duration,
};

use flightdeck_map::airspace::tfr::{INDEX_PATH, TfrCatalog};
use flightdeck_notam::NotamCoordinator;
use flightdeck_store::CacheStore;
use futures_util::{StreamExt, stream};
use reqwest::Client;

use super::DownloadedGraphicBatch;

const SNAPSHOT_KEY: &str = "flightdeck.notam-cache.v1";
const LEGACY_CACHE_KEY: &str = "flightdeck.faa-graphic-tfr.v1";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub(super) fn load_restored(now_utc_s: i64) -> (NotamCoordinator, Option<CacheStore>) {
    let Ok(store) = CacheStore::in_memory() else {
        return (NotamCoordinator::new(), None);
    };
    if let Some(local) = storage()
        && let Ok(Some(hex)) = local.get_item(SNAPSHOT_KEY)
        && let Some(bytes) = decode_hex(&hex)
        && store.import_bytes(&bytes).is_ok()
        && let Ok(coord) = NotamCoordinator::load_from_cache(&store, now_utc_s)
    {
        return (coord, Some(store));
    }
    if let Some(local) = storage()
        && let Ok(Some(json)) = local.get_item(LEGACY_CACHE_KEY)
        && let Ok(legacy) = serde_json::from_str::<TfrCatalog>(&json)
    {
        let mut coord = NotamCoordinator::new();
        let _empty = coord.ingest_graphic_tfr_index("[]", legacy.checked_at());
        for (id, bytes) in legacy.export_entries() {
            if let Ok(xml_or_entry) = std::str::from_utf8(&bytes) {
                let mut map = BTreeMap::new();
                map.insert(id, xml_or_entry.to_owned());
                let _ = coord.ingest_graphic_tfr_details(&map, now_utc_s);
            }
        }
        return (coord, Some(store));
    }
    (NotamCoordinator::new(), Some(store))
}

pub(super) fn persist_snapshot(bytes: &[u8]) {
    if let Some(local) = storage() {
        local.set_item(SNAPSHOT_KEY, &encode_hex(bytes)).ok();
    }
}

pub(super) fn request(cache: Arc<TfrCatalog>, now: i64) -> mpsc::Receiver<DownloadedGraphicBatch> {
    let (tx, rx) = mpsc::channel();
    wasm_bindgen_futures::spawn_local(async move {
        let Some(batch) = download(&cache, now).await else {
            tracing::warn!("FAA graphic index unavailable. Check the EFB relay and NOTAMs");
            return;
        };
        tx.send(batch).ok();
    });
    rx
}

async fn download(cache: &TfrCatalog, now: i64) -> Option<DownloadedGraphicBatch> {
    let origin = web_sys::window()?.location().origin().ok()?;
    let client = Client::builder().build().ok()?;
    let index_json = get(&client, &origin, INDEX_PATH).await?;
    let catalog = cache.reconcile(&index_json, now).ok()?;
    let mut downloads = stream::iter(catalog.pending())
        .map(|request| {
            let fetch = get(&client, &origin, request.path);
            async move { (request.id, fetch.await) }
        })
        .buffer_unordered(4);
    let mut details = BTreeMap::new();
    while let Some((id, xml)) = downloads.next().await {
        if let Some(body) = xml {
            details.insert(id, body);
        } else {
            tracing::warn!(%id, "FAA graphic detail unavailable");
        }
    }
    Some(DownloadedGraphicBatch {
        index_json,
        details,
        now_utc_s: now,
    })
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

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for &b in bytes {
        let hi = HEX.get(usize::from(b >> 4)).copied().unwrap_or(b'0');
        let lo = HEX.get(usize::from(b & 0x0f)).copied().unwrap_or(b'0');
        out.push(char::from(hi));
        out.push(char::from(lo));
    }
    out
}

fn decode_hex(raw: &str) -> Option<Vec<u8>> {
    let bytes = raw.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut iter = bytes.iter().copied();
    while let (Some(h), Some(l)) = (iter.next(), iter.next()) {
        let hi = hex_nibble(h)?;
        let lo = hex_nibble(l)?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
