//! Integration tests for the choice of offline files across the C ABI.

use core::{ptr, slice};
use std::ffi::CString;

use flightdeck_ffi::{
    FlightDeckByteBuffer, flightdeck_byte_buffer_free, flightdeck_offline_areas_json,
    flightdeck_offline_outline_json, flightdeck_offline_plan_json, flightdeck_terrain_cut,
    flightdeck_tile_archive_parts_json,
};
use serde_json::{Value, json};

type Entry = unsafe extern "C" fn(*const core::ffi::c_char) -> FlightDeckByteBuffer;

fn reply(entry: Entry, request: Option<Value>) -> Value {
    let request = request.map(|r| CString::new(r.to_string()).unwrap());
    // SAFETY: The request is null or a valid C string.
    let answer = unsafe { entry(request.as_ref().map_or(ptr::null(), |r| r.as_ptr())) };
    serde_json::from_slice(&take(answer)).unwrap()
}

/// The bytes of an answer, which is given back.
fn take(answer: FlightDeckByteBuffer) -> Vec<u8> {
    if answer.ptr.is_null() {
        return Vec::new();
    }
    // SAFETY: The library filled the buffer, and it is freed once.
    unsafe {
        let bytes = slice::from_raw_parts(answer.ptr, answer.len).to_vec();
        flightdeck_byte_buffer_free(answer);
        bytes
    }
}

#[test]
fn a_place_can_be_drawn() {
    let (kewr, kbos) = ([40.6925, -74.1687], [42.3629, -71.0064]);
    let route = json!({ "kind": "route", "places": [kewr, kbos], "airports": [kewr, kbos] });
    let drawn = reply(
        flightdeck_offline_outline_json,
        Some(json!({ "place": route })),
    );
    let ring = drawn["edge"][0][0].as_array().unwrap();
    assert!(ring.len() > 60 && ring.first() == ring.last());
    assert!(drawn["path"].as_array().unwrap().len() > 2);
    assert!(reply(flightdeck_offline_outline_json, None)["error"].is_object());
}

#[test]
fn a_choice_becomes_the_files_to_have() {
    let kewr = [40.6925, -74.1687];
    let kbos = [42.3629, -71.0064];
    let plan = reply(
        flightdeck_offline_plan_json,
        Some(json!({
            "choice": {
                "products": ["vfrCharts", "plates"],
                "areas": [
                    { "id": "home", "place": { "kind": "named", "area": "us-nj" } },
                    { "id": "near", "place": { "kind": "around", "centre": kewr, "radiusNm": 100.0 } },
                    {
                        "id": "flight",
                        "place": { "kind": "route", "places": [kewr, kbos], "airports": [kewr, kbos] },
                        "untilS": 1_798_000_000.0
                    }
                ],
                "kept": ["los-angeles"]
            },
            "published": [
                { "key": "new-york", "product": "vfrCharts", "bytes": 60, "boxes": [[-77.3, 39.8, -68.8, 44.3]] },
                {
                    "key": "los-angeles", "product": "vfrCharts", "bytes": 50,
                    "boxes": [[-121.7, 31.9, -114.9, 36.3]], "installed": true
                },
                {
                    "key": "dtpp/ne-1", "product": "plates", "bytes": 90,
                    "boxes": [[-73.8, 40.9, -66.9, 47.5]], "states": ["MA", "CT"]
                },
                { "key": "terrain/east", "product": "terrain", "bytes": 9, "boxes": [[-90.0, 40.0, -67.0, 55.0]] },
                {
                    "key": "seattle", "product": "vfrCharts", "bytes": 40,
                    "boxes": [[-125.0, 44.5, -117.0, 49.0]], "installed": true, "cameWithArea": true
                }
            ],
            "nowS": 1_797_900_000.0
        })),
    );
    assert_eq!(
        plan["files"],
        json!([
            { "key": "new-york", "product": "vfrCharts", "areas": ["home", "near", "flight"], "whole": true, "installed": false },
            { "key": "los-angeles", "product": "vfrCharts", "areas": [], "whole": true, "installed": true },
            { "key": "dtpp/ne-1", "product": "plates", "areas": ["near", "flight"], "whole": true, "installed": false }
        ])
    );
    assert_eq!(plan["areas"][0]["missingBytes"], json!(60));
    assert_eq!(
        plan["areas"][2]["products"][1]["keys"],
        json!(["dtpp/ne-1"])
    );
    assert_eq!(
        (&plan["bytes"], &plan["missingBytes"]),
        (&json!(200), &json!(150))
    );
    assert_eq!(plan["unneeded"], json!(["seattle"]));

    let refused = reply(flightdeck_offline_plan_json, None);
    assert!(refused.to_string().contains("InvalidArgument"), "{refused}");
}

#[test]
fn an_area_is_found_by_its_name() {
    let found = reply(
        flightdeck_offline_areas_json,
        Some(json!({ "text": "new j" })),
    );
    assert_eq!(
        found,
        json!([{
            "id": "us-nj", "title": "New Jersey", "group": "United States",
            "states": ["NJ"], "boxes": [[-75.6, 38.9, -73.8, 41.4]]
        }])
    );
    let all = reply(flightdeck_offline_areas_json, Some(json!({ "text": "" })));
    assert!(
        all.as_array().is_some_and(|areas| areas.len() > 90),
        "{all}"
    );
}

/// An archive with one tile, that of the whole world, and its two parts of an index.
fn world_archive() -> Vec<u8> {
    let tile = b"the world";
    // One entry: number 0, a run of 1, its length, and the first byte (plus one).
    let directory = [1, 0, 1, tile.len() as u8, 1];
    let mut archive = b"PMTiles\x03".to_vec();
    let tiles_at = 127 + directory.len() as u64;
    for number in [127, 5, tiles_at, 0, tiles_at, 0, tiles_at, 9, 1, 1, 1] {
        archive.extend(u64::to_le_bytes(number));
    }
    // Ordered, nothing packed, WebP, zoom 0 only; no bounds and no centre.
    archive.extend([1, 1, 1, 4, 0, 0]);
    archive.resize(127, 0);
    archive.extend(directory);
    archive.extend(tile);
    archive
}

#[test]
fn terrain_is_cut_out_of_an_archive() {
    let archive = world_archive();
    // SAFETY: The pointer and the length are those of a live vector.
    let parts = take(unsafe { flightdeck_tile_archive_parts_json(archive.as_ptr(), 127) });
    let parts: Value = serde_json::from_slice(&parts).unwrap();
    assert_eq!(
        parts,
        json!([{ "offset": 127, "length": 5 }, { "offset": 132, "length": 0 }])
    );

    let cut = |request: Value, index: &[u8]| {
        let request = CString::new(request.to_string()).unwrap();
        // SAFETY: The text is a valid C string and the index a live slice.
        let cut = unsafe { flightdeck_terrain_cut(request.as_ptr(), index.as_ptr(), index.len()) };
        let plan: Value = serde_json::from_slice(&take(cut.plan_json)).unwrap();
        (plan, take(cut.start))
    };
    let places = json!([{ "kind": "around", "centre": [40.7, -74.2], "radiusNm": 50.0 }]);
    let one = json!([{ "root": 5, "leaves": 0 }]);
    let (plan, mut made) = cut(
        json!({ "places": places, "published": one }),
        &archive[..132],
    );
    let read = json!({ "source": 0, "offset": 132, "length": 9 });
    assert_eq!(plan, json!({ "reads": [read], "tiles": 1, "bytes": 9 }));
    made.extend(&archive[132..]);
    assert_eq!(made.len(), archive.len());

    // The archive just made holds the tile, so nothing is left to read.
    let both = [&archive[..132], &made[..132]].concat();
    let request = json!({ "places": places, "published": one, "held": one });
    let (plan, _) = cut(request, &both);
    assert_eq!(plan, json!({ "reads": [], "tiles": 0, "bytes": 0 }));

    let (refused, start) = cut(
        json!({ "places": places, "published": one }),
        &archive[..130],
    );
    assert!(
        refused["error"]["code"] == "PmTiles" && start.is_empty(),
        "{refused}"
    );
}
