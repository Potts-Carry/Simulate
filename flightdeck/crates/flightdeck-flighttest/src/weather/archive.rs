//! Compare only fields that an archive and this particular TWGO item share.
use super::{Book, TwgoDecodedItem, Value, distance, text, valid};
use flightdeck_link::fisb::twgo::{FisBGraphicalAdvisory, NoticeKind};

type Point = (f64, f64);

pub(super) fn equal_text(a: &str, b: &str) -> bool {
    fn body(s: &str) -> &str {
        let s = s.trim_end();
        s.strip_suffix('=').unwrap_or(s)
    }
    body(a).split_whitespace().eq(body(b).split_whitespace())
}

fn point(v: &Value) -> Option<Point> {
    let (lat, lon) = match v.as_array().map(Vec::as_slice) {
        Some([a, b]) => (a.as_f64()?, b.as_f64()?),
        None => (v.get("lat")?.as_f64()?, v.get("lon")?.as_f64()?),
        _ => return None,
    };
    valid(lat, lon).then_some((lat, lon))
}

fn close(a: Point, b: Point) -> bool {
    distance(a.0, a.1, b.0, b.1) <= 0.1
}

// A vertex cannot satisfy two archive points. Reassign earlier matches
// when neighbouring vertices both lie inside one tolerance circle.
fn assign(
    i: usize,
    options: &[Vec<usize>],
    used: &mut [bool],
    owner: &mut [Option<usize>],
) -> bool {
    let Some(choices) = options.get(i) else {
        return false;
    };
    for &j in choices {
        let Some(visited) = used.get_mut(j) else {
            continue;
        };
        if std::mem::replace(visited, true) {
            continue;
        }
        if owner
            .get(j)
            .copied()
            .flatten()
            .is_none_or(|old| assign(old, options, used, owner))
            && let Some(slot) = owner.get_mut(j)
        {
            *slot = Some(i);
            return true;
        }
    }
    false
}
fn same_vertices(a: &[Point], b: &[Point]) -> bool {
    fn open(points: &[Point]) -> &[Point] {
        if let [first, .., last] = points
            && points.len() >= 3
            && close(*first, *last)
        {
            return points.split_last().map_or(points, |(_, rest)| rest);
        }
        points
    }
    // Try all distinct vertices before considering a closing point. Both
    // rings may be closed but start at different vertices.
    if matching(a, b) {
        return true;
    }
    let (a_open, b_open) = (open(a), open(b));
    (a_open.len() != a.len() || b_open.len() != b.len()) && matching(a_open, b_open)
}
fn matching(a: &[Point], b: &[Point]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let options = a
        .iter()
        .map(|&p| {
            b.iter()
                .enumerate()
                .filter_map(|(j, &q)| close(p, q).then_some(j))
                .collect()
        })
        .collect::<Vec<_>>();
    let mut owner = vec![None; b.len()];
    (0..a.len()).all(|i| assign(i, &options, &mut vec![false; b.len()], &mut owner))
}
fn graphic(g: &FisBGraphicalAdvisory, row: &Value, utc: Option<i64>) -> Option<Result<(), String>> {
    let mut difference = None;
    if let Some(v) = row.get("cancelled")
        && g.cancelled != v.as_bool()?
    {
        difference = Some("cancellation status differs".into());
    }
    if g.cancelled {
        row.get("cancelled")?;
        return Some(difference.map_or(Ok(()), Err));
    }
    if let Some(value) = row.get("radius_nm") {
        let expected = value.as_f64()?;
        if g.radius_nm.is_none_or(|r| (r - expected).abs() > 0.1) {
            difference.get_or_insert_with(|| format!("radius differs from {expected} NM"));
        }
    }
    if g.product_id == 8 && (row.get("start_utc_s").is_some() || row.get("end_utc_s").is_some()) {
        let (start, end) = g.tfr_window(utc?);
        for (key, bound) in [("start_utc_s", start), ("end_utc_s", end)] {
            if let Some(value) = row.get(key)
                && bound? != value.as_i64()?
            {
                difference.get_or_insert_with(|| format!("{key} differs"));
            }
        }
    }
    for (key, label, ft) in [("base_ft", "base", g.base_ft), ("top_ft", "top", g.top_ft)] {
        if let Some(v) = row.get(key) {
            let expected = v.as_f64()?;
            if f64::from(ft) != expected {
                difference.get_or_insert_with(|| format!("{label} {ft} ft, archive {expected} ft"));
            }
        }
    }
    if let Some(v) = row.get("points") {
        let points = v.as_array()?;
        if points.is_empty() {
            return None;
        }
        if points.len() > 1024
            || !same_vertices(
                &g.positions,
                &points.iter().map(point).collect::<Option<Vec<_>>>()?,
            )
        {
            difference.get_or_insert_with(|| "vertices do not match within 0.1 NM".into());
        }
    }
    Some(difference.map_or(Ok(()), Err))
}

pub(super) fn compare(
    id: u16,
    item: &TwgoDecodedItem,
    utc: Option<i64>,
    book: &mut Book,
) -> Option<()> {
    let (test, file) = if id == 8 {
        ("fisb-tfr", "tfr.json")
    } else {
        ("fisb-advisories", "advisories.json")
    };
    let (key, kind, comparison) = match item {
        TwgoDecodedItem::Text {
            report_id,
            text: content,
            key,
            ..
        } => {
            if id == 8 && key.classify(content) != NoticeKind::Tfr {
                return None;
            }
            if !content.trim().is_empty() {
                book.session.receipt_id(test, report_id);
            }
            let row = book.reference(file, utc, |r| {
                text(r, "id") == Some(report_id) && text(r, "text").is_some()
            })?;
            (
                report_id,
                "text",
                equal_text(content, text(row, "text")?)
                    .then_some(())
                    .ok_or_else(|| "report text differs".to_owned()),
            )
        }
        TwgoDecodedItem::Graphical(g) => {
            if id != 8 {
                book.session.receipt_id(test, &g.advisory_id);
            }
            let row = book.reference(file, utc, |r| {
                text(r, "id") == Some(&g.advisory_id)
                    && [
                        "cancelled",
                        "base_ft",
                        "top_ft",
                        "points",
                        "radius_nm",
                        "start_utc_s",
                        "end_utc_s",
                    ]
                    .iter()
                    .any(|k| r.get(k).is_some())
            })?;
            (&g.advisory_id, "graphic", graphic(g, row, utc)?)
        }
    };
    book.identify(test, key);
    book.add(
        test,
        0,
        comparison.is_ok(),
        comparison
            .err()
            .unwrap_or_else(|| format!("product {id} {kind} matches")),
        "normalized text or supplied shape fields, 0.1 NM",
    );
    Some(())
}
