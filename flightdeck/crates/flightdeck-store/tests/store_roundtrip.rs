//! Roundtrip and schema-safety tests for `CacheStore` and `UserStore`.

use flightdeck_store::{
    CACHE_SCHEMA_VERSION, CacheStore, CacheWriteBatch, StoreError, USER_SCHEMA_VERSION, UserStore,
    UserWriteBatch, decode_op_key, decode_pair_key, encode_op_key, encode_pair_key,
};

#[test]
fn binary_key_codecs_are_collision_free_and_ordered() {
    let k1 = encode_pair_key("a:b", "c");
    let k2 = encode_pair_key("a", "b:c");
    assert_ne!(k1, k2);
    assert_eq!(decode_pair_key(&k1), Some(("a:b".into(), "c".into())));
    assert_eq!(decode_pair_key(&k2), Some(("a".into(), "b:c".into())));

    let op1 = encode_op_key("u1", "fleet", 1);
    let op2 = encode_op_key("u1", "fleet", 256);
    assert!(op1 < op2);
    assert_eq!(
        decode_op_key(&op2),
        Some(("u1".into(), "fleet".into(), 256))
    );
}

#[test]
fn in_memory_cache_and_user_snapshot_roundtrip() {
    let cache = CacheStore::in_memory().unwrap();
    let mut batch = CacheWriteBatch::default();
    CacheStore::stage_notam_upsert(&mut batch, "faa_nms", "fdc:6/3491", b"notam-1".to_vec());
    batch
        .notam_tombstones
        .put(b"fdc:6/9999".to_vec(), b"tomb".to_vec());
    batch.graphic_tfr.put(b"6/3491".to_vec(), b"gtfr".to_vec());
    batch.briefing_meta.put(b"b-1".to_vec(), b"brief".to_vec());
    batch
        .weather_products
        .put(b"metar:KEWR".to_vec(), b"vfr".to_vec());
    batch
        .meta
        .put(b"cursor_utc".to_vec(), b"2026-12-18T00:00:00Z".to_vec());
    cache.apply_batch(&batch).unwrap();

    let exported = cache.export_bytes().unwrap();
    let restored = CacheStore::in_memory().unwrap();
    restored.import_bytes(&exported).unwrap();

    assert_eq!(
        restored.get_meta("cursor_utc").unwrap(),
        Some(b"2026-12-18T00:00:00Z".to_vec())
    );
    assert_eq!(
        restored.list_notam_contributions().unwrap(),
        vec![("faa_nms".into(), "fdc:6/3491".into(), b"notam-1".to_vec())]
    );
    assert_eq!(
        restored.list_notam_tombstones().unwrap(),
        vec![("fdc:6/9999".into(), b"tomb".to_vec())]
    );
    assert_eq!(
        restored.list_graphic_tfrs().unwrap(),
        vec![("6/3491".into(), b"gtfr".to_vec())]
    );
    assert_eq!(
        restored.list_briefing_meta().unwrap(),
        vec![("b-1".into(), b"brief".to_vec())]
    );
    assert_eq!(
        restored.list_weather_products().unwrap(),
        vec![("metar:KEWR".into(), b"vfr".to_vec())]
    );

    let user = UserStore::in_memory().unwrap();
    user.put_loro_snapshot("pilot-1", "fleet", b"snap".to_vec())
        .unwrap();
    user.append_loro_pending_op("pilot-1", "fleet", 1, b"op1".to_vec())
        .unwrap();
    user.append_loro_pending_op("pilot-1", "fleet", 2, b"op2".to_vec())
        .unwrap();
    user.put_local_state("atc_status", "plan-1", b"ACTIVE".to_vec())
        .unwrap();

    let user_bytes = user.export_bytes().unwrap();
    let user2 = UserStore::in_memory().unwrap();
    user2.import_bytes(&user_bytes).unwrap();
    assert_eq!(
        user2.get_loro_snapshot("pilot-1", "fleet").unwrap(),
        Some(b"snap".to_vec())
    );
    assert_eq!(
        user2
            .list_loro_pending_ops("pilot-1", "fleet")
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        user2.get_local_state("atc_status", "plan-1").unwrap(),
        Some(b"ACTIVE".to_vec())
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_redb_cache_rebuilds_on_schema_mismatch_and_persists_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Caches/flightdeck-cache.redb");

    {
        let cache = CacheStore::open(&path).unwrap();
        let mut batch = CacheWriteBatch::default();
        CacheStore::stage_notam_upsert(&mut batch, "faa_nms", "dom:EWR:12/045", b"rwy".to_vec());
        batch.meta.put(b"etag".to_vec(), b"W/\"g1\"".to_vec());
        cache.apply_batch(&batch).unwrap();
    }

    {
        let cache = CacheStore::open(&path).unwrap();
        assert_eq!(cache.get_meta("etag").unwrap(), Some(b"W/\"g1\"".to_vec()));
        assert_eq!(cache.list_notam_contributions().unwrap().len(), 1);

        // Simulate an incompatible older schema version on disk.
        let mut bad_ver = CacheWriteBatch::default();
        bad_ver.meta.put(
            b"schema_version".to_vec(),
            (CACHE_SCHEMA_VERSION + 99).to_be_bytes().to_vec(),
        );
        cache.apply_batch(&bad_ver).unwrap();
    }

    // Reopening CacheStore cleanly clears stale cache and stamps current version.
    let rebuilt = CacheStore::open(&path).unwrap();
    assert!(rebuilt.list_notam_contributions().unwrap().is_empty());
    assert_eq!(rebuilt.get_meta("etag").unwrap(), None);
    assert_eq!(
        rebuilt.get_meta("schema_version").unwrap(),
        Some(CACHE_SCHEMA_VERSION.to_be_bytes().to_vec())
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_redb_user_store_persists_loro_and_refuses_silent_wipe_on_mismatch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Application Support/flightdeck-user.redb");

    {
        let user = UserStore::open(&path).unwrap();
        user.put_loro_snapshot("u1", "profile", b"prof-snap".to_vec())
            .unwrap();
        user.append_loro_pending_op("u1", "profile", 10, b"op10".to_vec())
            .unwrap();
        user.append_loro_pending_op("u1", "profile", 2, b"op2".to_vec())
            .unwrap();
        user.append_loro_pending_op("u1", "profile", 1, b"op1".to_vec())
            .unwrap();
        user.put_loro_sync_cursor("u1", "profile", b"vv:10".to_vec())
            .unwrap();
        user.put_local_state("atc_filing", "fpl-1", b"PROPOSED".to_vec())
            .unwrap();
        user.put_local_state("pack_manifest", "airac-2612", b"sha256:abc".to_vec())
            .unwrap();
    }

    {
        let user = UserStore::open(&path).unwrap();
        let ops = user.list_loro_pending_ops("u1", "profile").unwrap();
        let seqs: Vec<u64> = ops.iter().map(|o| o.seq).collect();
        assert_eq!(seqs, vec![1, 2, 10]);

        assert_eq!(
            user.prune_loro_pending_ops_up_to("u1", "profile", 2)
                .unwrap(),
            2
        );
        let remaining: Vec<u64> = user
            .list_loro_pending_ops("u1", "profile")
            .unwrap()
            .into_iter()
            .map(|o| o.seq)
            .collect();
        assert_eq!(remaining, vec![10]);

        assert_eq!(
            user.get_loro_sync_cursor("u1", "profile").unwrap(),
            Some(b"vv:10".to_vec())
        );
        assert_eq!(
            user.list_local_namespace("atc_filing").unwrap(),
            vec![("fpl-1".into(), b"PROPOSED".to_vec())]
        );

        // Corrupt schema_version to trigger SchemaMismatch on next open.
        let mut batch = UserWriteBatch::default();
        batch.meta.put(
            b"schema_version".to_vec(),
            (USER_SCHEMA_VERSION + 1).to_be_bytes().to_vec(),
        );
        user.apply_batch(&batch).unwrap();
    }

    let err = UserStore::open(&path).err().unwrap();
    assert_eq!(
        err,
        StoreError::SchemaMismatch {
            found: USER_SCHEMA_VERSION + 1,
            expected: USER_SCHEMA_VERSION,
        }
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_redb_repeated_open_reuses_handle_without_blocking_or_data_loss() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Application Support/shared-user.redb");

    let h1 = UserStore::open(&path).unwrap();
    h1.put_local_state("prefs", "theme", b"dark".to_vec())
        .unwrap();

    for _ in 0..8 {
        let h_next = UserStore::open(&path).unwrap();
        assert_eq!(
            h_next.get_local_state("prefs", "theme").unwrap(),
            Some(b"dark".to_vec())
        );
    }

    h1.put_local_state("prefs", "units", b"kt".to_vec())
        .unwrap();
    let h_final = UserStore::open(&path).unwrap();
    assert_eq!(
        h_final.get_local_state("prefs", "units").unwrap(),
        Some(b"kt".to_vec())
    );
}
