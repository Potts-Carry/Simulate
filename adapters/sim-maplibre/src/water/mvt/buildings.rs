//! Building outlines and heights of the OpenMapTiles `building` layer.

use super::{
    TagVal, WaterPolygon, WireCursor, decode_polygon_rings, group_rings_into_polygons, layers,
    read_feature_parts, read_layer_parts,
};
use crate::towns::Outline;

/// Height of a building that the map gives none, in metres.
const USUAL_HEIGHT_M: f64 = 5.0;
/// No building is taller than this. Larger numbers are mistakes in the map.
const MAX_HEIGHT_M: f64 = 900.0;

#[derive(Debug, PartialEq)]
struct Tags {
    height_m: f64,
    floor_m: f64,
    colour: Option<[u8; 3]>,
}

/// All buildings of a tile, in shares of the side of the tile.
pub(crate) fn decode(tile: &[u8]) -> Vec<Outline> {
    let mut out = Vec::new();
    for layer in layers(tile, b"building") {
        let layer = read_layer_parts(layer);
        for feature in layer
            .feature_slices
            .iter()
            .filter_map(|f| read_feature_parts(f))
        {
            if feature.geom_type != 3 {
                continue;
            }
            let Some(tags) = tags(feature.tags_bytes, &layer.keys, &layer.values) else {
                continue;
            };
            let mut polygons = Vec::new();
            let rings = decode_polygon_rings(feature.geom_bytes);
            group_rings_into_polygons(rings, layer.extent, false, &mut polygons);
            out.extend(polygons.into_iter().map(|p| outline(p, &tags)));
        }
    }
    out
}

fn outline(polygon: WaterPolygon, tags: &Tags) -> Outline {
    let share = |ring: Vec<[f64; 2]>| -> Vec<[f64; 2]> {
        ring.into_iter()
            .map(|p| p.map(|v| v / polygon.extent))
            .collect()
    };
    Outline {
        exterior: share(polygon.exterior),
        holes: polygon.holes.into_iter().map(share).collect(),
        height_m: tags.height_m as f32,
        floor_m: tags.floor_m as f32,
        colour: tags.colour,
    }
}

/// `None` for an outline whose parts the map lists on their own.
fn tags(bytes: &[u8], keys: &[String], values: &[TagVal]) -> Option<Tags> {
    let mut out = Tags {
        height_m: USUAL_HEIGHT_M,
        floor_m: 0.0,
        colour: None,
    };
    let mut cursor = WireCursor::new(bytes);
    while !cursor.is_eof() {
        let key = usize::try_from(cursor.read_varint()?).ok()?;
        let value = usize::try_from(cursor.read_varint()?).ok()?;
        let (Some(key), Some(value)) = (keys.get(key), values.get(value)) else {
            continue;
        };
        match (key.as_str(), value) {
            ("hide_3d", TagVal::Bool(true) | TagVal::Int(1)) => return None,
            ("render_height", v) => out.height_m = number(v).unwrap_or(out.height_m),
            ("render_min_height", v) => out.floor_m = number(v).unwrap_or(out.floor_m),
            ("colour", TagVal::Str(name)) => out.colour = hex(name),
            _ => {}
        }
    }
    out.height_m = out.height_m.clamp(2.5, MAX_HEIGHT_M);
    out.floor_m = out.floor_m.clamp(0.0, MAX_HEIGHT_M);
    (out.floor_m + 0.5 < out.height_m).then_some(out)
}

fn number(value: &TagVal) -> Option<f64> {
    match value {
        TagVal::Int(v) => Some(*v as f64),
        TagVal::Real(v) => Some(*v).filter(|v| v.is_finite()),
        _ => None,
    }
}

fn hex(name: &str) -> Option<[u8; 3]> {
    let digits = name.strip_prefix('#').filter(|d| d.len() == 6)?;
    let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_colours_and_hidden_outlines_are_read() -> Result<(), &'static str> {
        let keys = ["render_height", "render_min_height", "colour", "hide_3d"].map(String::from);
        let values = [
            TagVal::Int(21),
            TagVal::Real(6.5),
            TagVal::Str("#a01020".into()),
            TagVal::Bool(true),
        ];
        let all = tags(&[0, 0, 1, 1, 2, 2], &keys, &values).ok_or("no tags")?;
        assert_eq!(all.height_m, 21.0);
        assert_eq!(all.floor_m, 6.5);
        assert_eq!(all.colour, Some([0xa0, 0x10, 0x20]));
        assert_eq!(tags(&[0, 0, 3, 3], &keys, &values), None);
        let plain = tags(&[], &keys, &values).ok_or("no usual height")?;
        assert_eq!((plain.height_m, plain.colour), (USUAL_HEIGHT_M, None));
        // A part that starts above its own top is a mistake in the map.
        assert_eq!(tags(&[0, 1, 1, 0], &keys, &values), None);
        assert_eq!(hex("red"), None);
        Ok(())
    }
}
