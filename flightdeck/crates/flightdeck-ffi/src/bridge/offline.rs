//! C-ABI entry points for what is kept on the device for use without a connection.

use core::ffi::c_char;
use core::slice;

use serde::Deserialize;
use serde_json::json;

use crate::bridge::FlightDeckByteBuffer;
use crate::bridge::fpl::{json_err, json_ok, read_json};
use flightdeck_core::FlightDeckError;
use flightdeck_map::offline::{
    ArchiveIndex, OfflineChoice, Place, PublishedFile, Reach, TerrainCut, cut_terrain, find_areas,
    plan_offline,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OfflinePlanRequest {
    choice: OfflineChoice,
    published: Vec<PublishedFile>,
    now_s: f64,
}

/// Works out the files for the chosen products and areas. The request is
/// `{"choice": {"products", "areas", "kept"}, "published": [..], "nowS": seconds since 1970}`;
/// the answer names the wanted files, what each area needs, and the files that came with an area
/// and that nothing asks for any more.
///
/// # Safety
///
/// `request_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_offline_plan_json(
    request_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<OfflinePlanRequest>(request_json, "request_json") } {
        Ok(request) => json_ok(&plan_offline(
            &request.choice,
            &request.published,
            request.now_s,
        )),
        Err(error) => error,
    }
}

#[derive(Deserialize)]
struct FindAreasRequest {
    text: String,
}

/// Finds the parts of the world that can be chosen by name. The request is `{"text": ".."}`; an
/// empty text finds all of them. The answer lists `id`, `title`, `group`, `states` and `boxes`
/// (west, south, east, north in degrees) in the order to show them.
///
/// # Safety
///
/// `request_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_offline_areas_json(
    request_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<FindAreasRequest>(request_json, "request_json") } {
        Ok(request) => json_ok(&find_areas(&request.text)),
        Err(error) => error,
    }
}

#[derive(Deserialize)]
struct OutlineRequest {
    place: Place,
}

/// Draws a place. The request is `{"place": {"kind", ..}}`; the answer is `{"edge", "path"}`, the
/// coordinates of a `GeoJSON` `MultiPolygon` and of a `LineString`, in degrees.
///
/// # Safety
///
/// `request_json` must be null or a valid NUL-terminated UTF-8 C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_offline_outline_json(
    request_json: *const c_char,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    match unsafe { read_json::<OutlineRequest>(request_json, "request_json") } {
        Ok(request) => json_ok(&request.place.outline()),
        Err(error) => error,
    }
}

/// Says where the index of a tile archive lies, from the first bytes of the archive. The answer
/// is `[{"offset", "length"}, {"offset", "length"}]`; the second part is empty for a small one.
///
/// # Safety
///
/// `header_ptr` must be null or point to `header_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_tile_archive_parts_json(
    header_ptr: *const u8,
    header_len: usize,
) -> FlightDeckByteBuffer {
    // SAFETY: Same contract as this function.
    let header = unsafe { bytes_at(header_ptr, header_len) };
    match ArchiveIndex::parts(header) {
        Ok(parts) => {
            json_ok(&parts.map(|(offset, length)| json!({"offset": offset, "length": length})))
        }
        Err(error) => json_err("PmTiles", error),
    }
}

/// How to make an archive of the terrain of some places.
#[repr(C)]
pub struct FlightDeckTerrainCut {
    /// `{"reads": [{"source", "offset", "length"}], "tiles", "bytes"}`, or an error.
    pub plan_json: FlightDeckByteBuffer,
    /// The first bytes of the new archive. The answers of the reads follow in their order.
    pub start: FlightDeckByteBuffer,
}

/// The lengths of the two parts of one index.
#[derive(Deserialize)]
struct IndexLengths {
    root: usize,
    leaves: usize,
}

#[derive(Deserialize)]
struct TerrainCutRequest {
    places: Vec<Place>,
    published: Vec<IndexLengths>,
    #[serde(default)]
    held: Vec<IndexLengths>,
}

impl TerrainCutRequest {
    /// Reads the indexes that lie behind each other in `bytes`.
    fn cut(&self, mut bytes: &[u8]) -> Result<TerrainCut, FlightDeckError> {
        let mut read = |all: &[IndexLengths]| {
            all.iter()
                .map(|own| {
                    let header = take(&mut bytes, ArchiveIndex::HEADER_BYTES as usize);
                    let root = take(&mut bytes, own.root);
                    ArchiveIndex::read(header, root, take(&mut bytes, own.leaves))
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let (published, held) = (read(&self.published)?, read(&self.held)?);
        let mut reach = Reach::default();
        for place in &self.places {
            reach.join(place.reach());
        }
        cut_terrain(&reach, &published, &held)
    }
}

/// # Safety
///
/// `ptr` must be null or point to `len` bytes that stay readable for `'a`.
unsafe fn bytes_at<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() {
        return &[];
    }
    // SAFETY: Same contract as this function.
    unsafe { slice::from_raw_parts(ptr, len) }
}

/// Takes `length` bytes off the front, or nothing when there are fewer.
fn take<'a>(bytes: &mut &'a [u8], length: usize) -> &'a [u8] {
    let (front, rest) = bytes.split_at_checked(length).unwrap_or_default();
    *bytes = rest;
    front
}

/// Plans an archive of the terrain of some places, out of published ones. The request is
/// `{"places": [..], "published": [{"root", "leaves"}], "held": [..]}`; `index` holds, for each
/// of `published` and then of `held`, the 127 bytes of the header and the two parts that
/// [`flightdeck_tile_archive_parts_json`] names, of those lengths. Tiles in one of `held` are
/// left out.
///
/// # Safety
///
/// `request_json` must be null or a valid NUL-terminated UTF-8 C string, and `index_ptr` null or
/// point to `index_len` readable bytes. The caller frees both buffers of the answer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn flightdeck_terrain_cut(
    request_json: *const c_char,
    index_ptr: *const u8,
    index_len: usize,
) -> FlightDeckTerrainCut {
    // SAFETY: Same contract as this function.
    let index = unsafe { bytes_at(index_ptr, index_len) };
    // SAFETY: Same contract as this function.
    let plan = unsafe { read_json::<TerrainCutRequest>(request_json, "request_json") }.and_then(
        |request| {
            request
                .cut(index)
                .map_err(|error| json_err("PmTiles", error))
        },
    );
    match plan {
        Ok(cut) => FlightDeckTerrainCut {
            plan_json: json_ok(&json!({
                "reads": cut.reads, "tiles": cut.tiles, "bytes": cut.bytes
            })),
            start: FlightDeckByteBuffer::from_vec(cut.start),
        },
        Err(error) => FlightDeckTerrainCut {
            plan_json: error,
            start: FlightDeckByteBuffer::empty(),
        },
    }
}
