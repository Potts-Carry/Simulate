//! OpenMapTiles land cover accompanying the hydrography in a vector tile.

use super::{
    DecodedMvtWater, MvtLayerParts, TagVal, WireCursor, decode_polygon_rings, read_feature_parts,
    read_layer_parts,
};

use crate::landcover::CoverArea;

pub(super) fn decode(bytes: &[u8], out: &mut DecodedMvtWater, full: bool) {
    let layer = read_layer_parts(bytes);
    for bytes in &layer.feature_slices {
        let Some(feature) = read_feature_parts(bytes) else {
            continue;
        };
        if feature.geom_type != 3 {
            continue;
        }
        let areas = match class(&layer, feature.tags_bytes) {
            Some("wood" | "forest") if full => &mut out.wood,
            Some("sand") => &mut out.sand,
            Some("rock") if full => &mut out.rock,
            Some("ice") if full => &mut out.ice,
            Some("grass" | "scrub") if full => &mut out.grass,
            _ => continue,
        };
        areas.push(CoverArea {
            extent: layer.extent,
            rings: decode_polygon_rings(feature.geom_bytes),
        });
    }
}

// Only port and industrial polygons mark sheltered hard banks. A town
// behind a public beach should not suppress the breakers in front of it.
pub(super) fn ports(bytes: &[u8], ports: &mut Vec<CoverArea>) {
    let layer = read_layer_parts(bytes);
    for bytes in &layer.feature_slices {
        let Some(feature) = read_feature_parts(bytes) else {
            continue;
        };
        if feature.geom_type == 3
            && matches!(
                class(&layer, feature.tags_bytes),
                Some("industrial" | "port" | "harbour")
            )
        {
            ports.push(CoverArea {
                extent: layer.extent,
                rings: decode_polygon_rings(feature.geom_bytes),
            });
        }
    }
}

fn class<'a>(layer: &'a MvtLayerParts<'_>, tags: &[u8]) -> Option<&'a str> {
    let mut cursor = WireCursor::new(tags);
    while !cursor.is_eof() {
        let key = usize::try_from(cursor.read_varint()?).ok()?;
        let value = usize::try_from(cursor.read_varint()?).ok()?;
        if layer.keys.get(key)? == "class"
            && let TagVal::Str(name) = layer.values.get(value)?
        {
            return Some(name);
        }
    }
    None
}
