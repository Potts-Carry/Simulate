//! Compare visits only. No merge, archive, guidance or send is involved.
use super::{Point, align};

pub(crate) fn difference(local: &[Point], panel: &[Point]) -> Option<String> {
    if local.len() == panel.len() && local.iter().zip(panel).all(|(a, b)| a.same(b)) {
        return None;
    }
    let sources = local.iter().collect::<Vec<_>>();
    let matched = align(&sources, panel, &[]);
    let mut used = vec![false; local.len()];
    for &i in matched.iter().flatten() {
        if let Some(slot) = used.get_mut(i) {
            *slot = true;
        }
    }
    let added = local
        .iter()
        .zip(used)
        .filter_map(|(p, found)| (!found).then_some(('+', p)));
    let removed = panel
        .iter()
        .zip(matched)
        .filter_map(|(p, m)| m.is_none().then_some(('−', p)));
    let mut changes = added.chain(removed);
    let names = changes
        .by_ref()
        .take(3)
        .map(|(sign, p)| format!("{sign}{}", p.ident))
        .collect::<Vec<_>>();
    let more = changes.count();
    let detail = if names.is_empty() {
        "order".to_owned()
    } else if more == 0 {
        names.join(", ")
    } else {
        format!("{} and {more} more", names.join(", "))
    };
    Some(format!("Differs from panel: {detail}"))
}
