//! Order-independent per-runway-end and per-operation adequacy evaluation.

use crate::models::{BriefingAirportInfo, BriefingAttentionItem, BriefingRunwaySegment};
use crate::ngb::notam::same_airport;
use std::collections::{BTreeMap, BTreeSet};

use super::parser::{
    EndDeclaredDistances, RunwayNotamDirective, min_opt, normalize_runway_end,
    parse_runway_notam_directives, runway_matches_segment,
};
use super::{BriefingRunwayAdequacy, RunwayEndAdequacy, RunwayOperationRequirements};

#[derive(Default)]
struct EndAccumulator {
    closed: bool,
    takeoff_closed: bool,
    landing_closed: bool,
    declared: EndDeclaredDistances,
    max_wingspan_ft: Option<i32>,
    unparsed_restriction: bool,
}

#[derive(Default)]
struct SegmentAccumulator {
    whole_closed: bool,
    partials_by_side: BTreeMap<String, i32>,
    end_a: EndAccumulator,
    end_b: EndAccumulator,
}

pub(super) fn evaluate_airport_adequacy(
    info: &BriefingAirportInfo,
    items: &[BriefingAttentionItem],
    req: RunwayOperationRequirements,
) -> BriefingRunwayAdequacy {
    let directives: Vec<RunwayNotamDirective> = items
        .iter()
        .filter(|i| same_airport(&info.code, &i.code))
        .map(parse_runway_notam_directives)
        .filter(|d| !d.targets.is_empty())
        .collect();

    let mut closed_labels = BTreeSet::new();
    let mut restrictions = BTreeSet::new();
    let mut open_count = 0usize;
    let mut closed_count = 0usize;
    let mut ends_out = Vec::new();

    for seg in &info.runway_segments {
        let acc = accumulate_segment(seg, &directives);
        let rwy_label = format!("{}/{}", seg.end_a, seg.end_b);
        record_segment_labels(seg, &rwy_label, &acc, &mut closed_labels, &mut restrictions);
        let phys_ft = if seg.length_m > 0.0 && seg.length_m.is_finite() {
            Some((seg.length_m * 3.280_84).round() as i32)
        } else {
            None
        };
        let partial_sum = acc
            .partials_by_side
            .values()
            .copied()
            .fold(0i32, i32::saturating_add);
        let phys_rem = phys_ft.map(|p| p.saturating_sub(partial_sum).max(0));

        let ea = build_end_adequacy(
            &rwy_label,
            &seg.end_a,
            phys_rem,
            acc.whole_closed,
            &acc.end_a,
            req,
        );
        let eb = build_end_adequacy(
            &rwy_label,
            &seg.end_b,
            phys_rem,
            acc.whole_closed,
            &acc.end_b,
            req,
        );

        if is_end_open(&ea) || is_end_open(&eb) {
            open_count = open_count.wrapping_add(1);
        } else {
            closed_count = closed_count.wrapping_add(1);
        }
        ends_out.push(ea);
        ends_out.push(eb);
    }

    ends_out.sort_by(|a, b| a.runway_label.cmp(&b.runway_label).then(a.end.cmp(&b.end)));
    summarize_airport_adequacy(
        &info.code,
        info.runway_segments.len(),
        open_count,
        closed_count,
        closed_labels,
        restrictions,
        ends_out,
        req,
    )
}

fn accumulate_segment(
    seg: &BriefingRunwaySegment,
    directives: &[RunwayNotamDirective],
) -> SegmentAccumulator {
    let mut acc = SegmentAccumulator::default();
    let ea_norm = normalize_runway_end(&seg.end_a);
    let eb_norm = normalize_runway_end(&seg.end_b);

    for d in directives {
        if !d.targets.iter().any(|t| runway_matches_segment(t, seg)) {
            continue;
        }
        acc.whole_closed |= d.whole_closed;
        for (side, len_ft) in &d.partial_closures {
            let entry = acc.partials_by_side.entry(side.clone()).or_insert(0);
            *entry = (*entry).max(*len_ft);
        }
        apply_end_flags(&d.closed_ends, seg, &ea_norm, &eb_norm, &mut acc, |e| {
            e.closed = true;
        });
        apply_end_flags(
            &d.takeoff_closed_ends,
            seg,
            &ea_norm,
            &eb_norm,
            &mut acc,
            |e| {
                e.takeoff_closed = true;
            },
        );
        apply_end_flags(
            &d.landing_closed_ends,
            seg,
            &ea_norm,
            &eb_norm,
            &mut acc,
            |e| {
                e.landing_closed = true;
            },
        );
        apply_end_flags(
            &d.unparsed_restriction_targets,
            seg,
            &ea_norm,
            &eb_norm,
            &mut acc,
            |e| {
                e.unparsed_restriction = true;
            },
        );
        merge_end_declared(&d.declared_by_target, seg, &ea_norm, &eb_norm, &mut acc);
        merge_end_wingspan(&d.wingspan_limits, seg, &ea_norm, &eb_norm, &mut acc);
    }
    acc
}

fn apply_end_flags(
    targets: &[String],
    seg: &BriefingRunwaySegment,
    ea_norm: &str,
    eb_norm: &str,
    acc: &mut SegmentAccumulator,
    mark: fn(&mut EndAccumulator),
) {
    for t in targets {
        if t.contains('/') && runway_matches_segment(t, seg) {
            mark(&mut acc.end_a);
            mark(&mut acc.end_b);
        } else {
            if t == ea_norm {
                mark(&mut acc.end_a);
            }
            if t == eb_norm {
                mark(&mut acc.end_b);
            }
        }
    }
}

fn merge_end_declared(
    declared: &[(String, EndDeclaredDistances)],
    seg: &BriefingRunwaySegment,
    ea_norm: &str,
    eb_norm: &str,
    acc: &mut SegmentAccumulator,
) {
    for (t, patch) in declared {
        if t.contains('/') && runway_matches_segment(t, seg) {
            combine_declared(&mut acc.end_a.declared, *patch);
            combine_declared(&mut acc.end_b.declared, *patch);
        } else {
            if t == ea_norm {
                combine_declared(&mut acc.end_a.declared, *patch);
            }
            if t == eb_norm {
                combine_declared(&mut acc.end_b.declared, *patch);
            }
        }
    }
}

fn merge_end_wingspan(
    limits: &[(String, i32)],
    seg: &BriefingRunwaySegment,
    ea_norm: &str,
    eb_norm: &str,
    acc: &mut SegmentAccumulator,
) {
    for &(ref t, lim) in limits {
        if t.contains('/') && runway_matches_segment(t, seg) {
            acc.end_a.max_wingspan_ft = min_opt(acc.end_a.max_wingspan_ft, Some(lim));
            acc.end_b.max_wingspan_ft = min_opt(acc.end_b.max_wingspan_ft, Some(lim));
        } else {
            if t == ea_norm {
                acc.end_a.max_wingspan_ft = min_opt(acc.end_a.max_wingspan_ft, Some(lim));
            }
            if t == eb_norm {
                acc.end_b.max_wingspan_ft = min_opt(acc.end_b.max_wingspan_ft, Some(lim));
            }
        }
    }
}

fn combine_declared(target: &mut EndDeclaredDistances, patch: EndDeclaredDistances) {
    target.tora_ft = min_opt(target.tora_ft, patch.tora_ft);
    target.toda_ft = min_opt(target.toda_ft, patch.toda_ft);
    target.asda_ft = min_opt(target.asda_ft, patch.asda_ft);
    target.lda_ft = min_opt(target.lda_ft, patch.lda_ft);
}

fn build_end_adequacy(
    rwy_label: &str,
    end_designator: &str,
    phys_rem_ft: Option<i32>,
    whole_closed: bool,
    end: &EndAccumulator,
    req: RunwayOperationRequirements,
) -> RunwayEndAdequacy {
    let eff_to = if whole_closed || end.closed || end.takeoff_closed {
        Some(0)
    } else {
        let declared_to = min_opt(end.declared.tora_ft, end.declared.asda_ft)
            .or(end.declared.toda_ft)
            .map(|d| min_opt(Some(d), end.declared.toda_ft).unwrap_or(d));
        match (declared_to, phys_rem_ft) {
            (Some(d), Some(rem)) => Some(d.min(rem).max(0)),
            (Some(d), None) => Some(d.max(0)),
            (None, rem) => rem,
        }
    };
    let eff_ldg = if whole_closed || end.closed || end.landing_closed {
        Some(0)
    } else {
        match (end.declared.lda_ft, phys_rem_ft) {
            (Some(lda), Some(rem)) => Some(lda.min(rem).max(0)),
            (Some(lda), None) => Some(lda.max(0)),
            (None, rem) => rem,
        }
    };

    let wingspan_blocked = end
        .max_wingspan_ft
        .is_some_and(|lim| req.aircraft_wingspan_ft.is_some_and(|span| span > lim));
    let restriction_unverified = end.unparsed_restriction
        || (end.max_wingspan_ft.is_some() && req.aircraft_wingspan_ft.is_none());

    let meets_to = eval_op(
        eff_to,
        req.required_takeoff_ft,
        wingspan_blocked,
        restriction_unverified,
    );
    let meets_ldg = eval_op(
        eff_ldg,
        req.required_landing_ft,
        wingspan_blocked,
        restriction_unverified,
    );

    RunwayEndAdequacy {
        runway_label: rwy_label.to_owned(),
        end: end_designator.to_owned(),
        effective_takeoff_ft: eff_to,
        effective_landing_ft: eff_ldg,
        tora_ft: end.declared.tora_ft,
        toda_ft: end.declared.toda_ft,
        asda_ft: end.declared.asda_ft,
        lda_ft: end.declared.lda_ft,
        max_wingspan_ft: end.max_wingspan_ft,
        wingspan_blocked,
        meets_takeoff: meets_to,
        meets_landing: meets_ldg,
    }
}

fn eval_op(
    effective_ft: Option<i32>,
    required_ft: Option<i32>,
    wingspan_blocked: bool,
    restriction_unverified: bool,
) -> Option<bool> {
    let req_len = required_ft?;
    if wingspan_blocked {
        return Some(false);
    }
    match effective_ft {
        Some(0) => Some(false),
        Some(avail) if avail < req_len => Some(false),
        Some(_) if restriction_unverified => None,
        Some(_) => Some(true),
        None => None,
    }
}

fn is_end_open(end: &RunwayEndAdequacy) -> bool {
    if end.wingspan_blocked {
        return false;
    }
    end.effective_takeoff_ft != Some(0) || end.effective_landing_ft != Some(0)
}

fn record_segment_labels(
    seg: &BriefingRunwaySegment,
    rwy_label: &str,
    acc: &SegmentAccumulator,
    closed_labels: &mut BTreeSet<String>,
    restrictions: &mut BTreeSet<String>,
) {
    if acc.whole_closed {
        closed_labels.insert(rwy_label.to_owned());
    } else if !acc.partials_by_side.is_empty() {
        let parts: Vec<String> = acc
            .partials_by_side
            .iter()
            .map(|(side, len)| format!("{side} {len} ft"))
            .collect();
        closed_labels.insert(format!("{rwy_label} ({} CLSD)", parts.join(" + ")));
    }
    for (end_name, end) in [(&seg.end_a, &acc.end_a), (&seg.end_b, &acc.end_b)] {
        if end.closed {
            closed_labels.insert(format!("RWY {end_name} CLSD"));
        } else {
            if end.takeoff_closed {
                restrictions.insert(format!("RWY {end_name} TKOF CLSD"));
            }
            if end.landing_closed || end.declared.lda_ft == Some(0) {
                restrictions.insert(format!("RWY {end_name} LDA 0 ft"));
            }
        }
        if let Some(span) = end.max_wingspan_ft {
            restrictions.insert(format!("RWY {end_name} MAX WINGSPAN {span} ft"));
        }
        if end.unparsed_restriction {
            restrictions.insert(format!("RWY {end_name} ACFT RESTRICTION"));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn summarize_airport_adequacy(
    airport_code: &str,
    total_runways: usize,
    open_count: usize,
    closed_count: usize,
    closed_labels: BTreeSet<String>,
    restrictions: BTreeSet<String>,
    ends_out: Vec<RunwayEndAdequacy>,
    req: RunwayOperationRequirements,
) -> BriefingRunwayAdequacy {
    let eligible_ends: Vec<&RunwayEndAdequacy> =
        ends_out.iter().filter(|e| !e.wingspan_blocked).collect();
    let longest_takeoff_ft =
        aggregate_max_distance(eligible_ends.iter().map(|e| e.effective_takeoff_ft));
    let longest_landing_ft =
        aggregate_max_distance(eligible_ends.iter().map(|e| e.effective_landing_ft));
    let longest_open_runway_ft = [longest_takeoff_ft, longest_landing_ft]
        .into_iter()
        .flatten()
        .max()
        .unwrap_or(0);

    let meets_to = aggregate_meets(
        req.required_takeoff_ft,
        ends_out.iter().map(|e| e.meets_takeoff),
    );
    let meets_ldg = aggregate_meets(
        req.required_landing_ft,
        ends_out.iter().map(|e| e.meets_landing),
    );
    let meets_required = combine_overall_meets(meets_to, meets_ldg);

    let closed_list: Vec<String> = closed_labels.into_iter().collect();
    let restriction_list: Vec<String> = restrictions.into_iter().collect();
    let dist_note = format_distance_summary(longest_takeoff_ft, longest_landing_ft);
    let closed_note = if closed_list.is_empty() {
        "none closed".to_owned()
    } else {
        format!("closed: {}", closed_list.join(", "))
    };
    let restr_note = if restriction_list.is_empty() {
        String::new()
    } else {
        format!("; {}", restriction_list.join(", "))
    };
    let summary = format!(
        "{airport_code}: {open_count}/{total_runways} RWYs usable, {dist_note} ({closed_note}{restr_note})"
    );

    BriefingRunwayAdequacy {
        airport: airport_code.to_owned(),
        open_runway_count: open_count,
        closed_runway_count: closed_count,
        longest_open_runway_ft,
        longest_takeoff_ft,
        longest_landing_ft,
        closed_runway_labels: closed_list,
        restrictions: restriction_list,
        meets_required_length: meets_required,
        meets_takeoff_length: meets_to,
        meets_landing_length: meets_ldg,
        runway_ends: ends_out,
        summary,
    }
}

fn aggregate_max_distance(vals: impl Iterator<Item = Option<i32>>) -> Option<i32> {
    let mut best: Option<i32> = None;
    let mut saw_unknown = false;
    for v in vals {
        match v {
            Some(d) => best = Some(best.map_or(d, |cur| cur.max(d))),
            None => saw_unknown = true,
        }
    }
    match (best, saw_unknown) {
        (Some(d), false) => Some(d),
        (Some(d), true) if d > 0 => Some(d),
        (_, true) => None,
        (None, false) => Some(0),
    }
}

fn aggregate_meets(
    required: Option<i32>,
    outcomes: impl Iterator<Item = Option<bool>>,
) -> Option<bool> {
    required?;
    let mut saw_unknown = false;
    let mut saw_any = false;
    for outcome in outcomes {
        saw_any = true;
        match outcome {
            Some(true) => return Some(true),
            None => saw_unknown = true,
            Some(false) => {}
        }
    }
    if !saw_any || saw_unknown {
        None
    } else {
        Some(false)
    }
}

fn combine_overall_meets(meets_to: Option<bool>, meets_ldg: Option<bool>) -> Option<bool> {
    match (meets_to, meets_ldg) {
        (None, None) => None,
        (Some(false), _) | (_, Some(false)) => Some(false),
        (None, Some(true)) | (Some(true), None) => None,
        (Some(true), Some(true)) => Some(true),
    }
}

fn format_distance_summary(longest_to: Option<i32>, longest_ldg: Option<i32>) -> String {
    match (longest_to, longest_ldg) {
        (Some(to), Some(ldg)) if to == ldg => format!("longest {to} ft"),
        (Some(to), Some(ldg)) => format!("max TO {to} / LDG {ldg} ft"),
        (Some(to), None) => format!("max TO {to} / LDG UNK"),
        (None, Some(ldg)) => format!("max TO UNK / LDG {ldg}"),
        (None, None) => "length UNK".to_owned(),
    }
}
