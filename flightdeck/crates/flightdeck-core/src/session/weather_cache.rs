//! Airmass weather cache persistence (`Caches/flightdeck-cache.redb` `weather_products` table)
//! and cold-start restoration preserving original ingestion timestamps for honest staleness.

use super::FlightDeckSession;
use flightdeck_store::{CacheStore, CacheWriteBatch};
use serde::{Deserialize, Serialize};

const METAR_SIGMET_TTL_S: i64 = 6 * 3600;
const TAF_AIRMET_LEIDOS_TTL_S: i64 = 12 * 3600;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CachedWeatherPayload {
    kind: String,
    ingested_utc_s: i64,
    expires_utc_s: i64,
    payload: Vec<u8>,
}

const fn weather_ttl_seconds(kind: &str) -> i64 {
    match kind.as_bytes() {
        b"metar" | b"sigmet" => METAR_SIGMET_TTL_S,
        _ => TAF_AIRMET_LEIDOS_TTL_S,
    }
}

impl FlightDeckSession {
    pub(super) fn persist_weather_product(
        &self,
        key: &str,
        kind: &str,
        ingested_utc_s: i64,
        payload: &[u8],
    ) {
        let Some(store) = &self.cache_store else {
            return;
        };
        let entry = CachedWeatherPayload {
            kind: kind.to_owned(),
            ingested_utc_s,
            expires_utc_s: ingested_utc_s.saturating_add(weather_ttl_seconds(kind)),
            payload: payload.to_vec(),
        };
        let Ok(encoded) = serde_json::to_vec(&entry) else {
            return;
        };
        let mut batch = CacheWriteBatch::default();
        batch.weather_products.put(key.as_bytes().to_vec(), encoded);
        drop(store.apply_batch(&batch));
    }

    /// `now_ms` is the monotonic clock that later reports are stamped with. The weather store
    /// measures age on it, so each payload gets the reading of the moment it was received.
    pub(super) fn restore_cached_weather(
        &mut self,
        store: &CacheStore,
        now_utc_s: i64,
        now_ms: u64,
    ) {
        let Ok(rows) = store.list_weather_products() else {
            return;
        };
        let mut cleanup = CacheWriteBatch::default();
        let mut current = Vec::new();
        for (key, bytes) in rows {
            let Ok(entry) = serde_json::from_slice::<CachedWeatherPayload>(&bytes) else {
                cleanup.weather_products.delete(key.into_bytes());
                continue;
            };
            if entry.expires_utc_s <= now_utc_s
                || now_utc_s < entry.ingested_utc_s.saturating_sub(3_600)
            {
                cleanup.weather_products.delete(key.into_bytes());
                continue;
            }
            current.push(entry);
        }
        // The weather store refuses a report received before the one it took in last.
        current.sort_by_key(|entry| entry.ingested_utc_s);
        let mut replayed_any = false;
        for entry in current {
            let received_utc_s = entry.ingested_utc_s.min(now_utc_s);
            let age_ms = now_utc_s
                .saturating_sub(received_utc_s)
                .unsigned_abs()
                .saturating_mul(1_000);
            if entry.kind == "metar" {
                self.barometer
                    .reports
                    .awc(&entry.payload, now_utc_s, now_ms);
            }
            replayed_any |= self.replay_cached_weather(
                &entry.kind,
                &entry.payload,
                received_utc_s,
                now_ms.saturating_sub(age_ms),
            );
        }
        if !cleanup.weather_products.deletes.is_empty() {
            drop(store.apply_batch(&cleanup));
        }
        if replayed_any {
            self.airmass.advance_time(now_utc_s, now_ms);
        }
    }

    fn replay_cached_weather(
        &mut self,
        kind: &str,
        payload: &[u8],
        ingested_utc_s: i64,
        ingested_ms: u64,
    ) -> bool {
        match kind {
            "metar" => self
                .airmass
                .ingest_awc_metars_json(payload, ingested_utc_s, ingested_ms)
                .is_ok_and(|n| n > 0),
            "taf" => self
                .airmass
                .ingest_awc_tafs_json(payload, ingested_utc_s, ingested_ms)
                .is_ok_and(|n| n > 0),
            "sigmet" => self
                .ingest_sigmets_json(payload, ingested_utc_s, ingested_ms)
                .is_ok_and(|n| n > 0),
            "airmet" => self
                .ingest_gairmets_json(payload, ingested_utc_s, ingested_ms)
                .is_ok_and(|n| n > 0),
            "leidos" => std::str::from_utf8(payload).ok().is_some_and(|s| {
                self.airmass
                    .ingest_leidos_weather_json(s, ingested_utc_s, ingested_ms)
                    > 0
            }),
            _ => false,
        }
    }
}
