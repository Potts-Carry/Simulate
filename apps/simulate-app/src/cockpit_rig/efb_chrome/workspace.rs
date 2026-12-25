//! Modern `Pilotage`-inspired Mission Planner, NavLog, Ad-Hoc Runway Delineation, and
//! Presets dock laid onto [`super::EfbChrome`].

mod adhoc_presets;
mod glance_pill;

use sim_maplibre::EfbDisplayMode;

use super::status_footer::{DockFoot, dock_foot};
use super::{EfbButton, EfbButtonTone, EfbChrome, EfbLabel, EfbPanel};
use crate::efb_plan::{ChipBadge, EfbPlanAction, EfbTab, EfbWorkspace, autocomplete_candidates};
use crate::esc_menu::catalog::HubCatalog;
use crate::esc_menu::view::Palette;
use crate::map_rig::EfbCommand;
use crate::world_surface::WorldSurfaceHandle;

const DOCK_W: f32 = 308.0;
/// The route tab's entry field with the gap under it.
const ROUTE_ENTRY_H: f32 = 28.0;
/// Places the route tab lists under its entry field at most.
const SUGGESTIONS: usize = 4;
/// Height of the listed places with the gap under them.
const SUGGESTIONS_H: f32 = SUGGESTIONS as f32 * 22.0 + 2.0;
/// Height of the route tab's three rows of actions.
const ROUTE_ACTIONS_H: f32 = 74.0;
/// Highest place of those rows in the route tab, which keeps room for chips above them.
const ROUTE_ACTIONS_MIN_Y: f32 = 96.0;
/// Middle of the nav log's totals line under the tab's top.
const NAVLOG_TOTAL_Y: f32 = 330.0;

impl EfbChrome {
    /// Enriches `self` with the cockpit [`EfbWorkspace`]: a compact active-leg glance pill
    /// in `CompactCorner` mode, or the full interactive Mission Planner & Ad-Hoc Runway dock
    /// in `ExpandedEfb` mode.
    pub fn attach_workspace(
        &mut self,
        ws: &EfbWorkspace,
        own_deg: [f64; 2],
        ground_speed_kt: f64,
        catalog: &HubCatalog,
        surface: &WorldSurfaceHandle,
    ) {
        if self.map == [0.0; 4] {
            if self.mode == EfbDisplayMode::CompactCorner
                && let Some(first) = self.buttons.first()
            {
                let [fx, fy, _, fh] = first.rect;
                let ap_on = ws.autopilot.is_engaged();
                self.buttons.push(EfbButton {
                    command: EfbCommand::Plan(EfbPlanAction::ToggleAutopilot),
                    rect: [fx - 74.0, fy, 70.0, fh],
                    label: if ap_on {
                        ws.autopilot.phase().badge()
                    } else {
                        "AP NAV"
                    }
                    .to_owned(),
                    active: ap_on,
                    tone: if ap_on {
                        EfbButtonTone::Emerald
                    } else {
                        EfbButtonTone::Standard
                    },
                });
            }
            return;
        }
        match self.mode {
            EfbDisplayMode::CompactCorner => {
                let [mx, my, _, _] = self.map;
                let ap_on = ws.autopilot.is_engaged();
                self.buttons.push(EfbButton {
                    command: EfbCommand::Plan(EfbPlanAction::ToggleAutopilot),
                    rect: [mx + 6.0, my + 6.0, 68.0, 18.0],
                    label: if ap_on {
                        ws.autopilot.phase().badge()
                    } else {
                        "AP NAV"
                    }
                    .to_owned(),
                    active: ap_on,
                    tone: if ap_on {
                        EfbButtonTone::Emerald
                    } else {
                        EfbButtonTone::Standard
                    },
                });
                glance_pill::attach_glance_pill(self, ws, own_deg, ground_speed_kt);
            }
            EfbDisplayMode::ExpandedEfb => {
                attach_expanded_dock(self, ws, own_deg, ground_speed_kt, catalog, surface);
            }
        }
    }
}

/// Height the open tab draws in, design units: the status under it leaves it this much.
fn tab_height(ws: &EfbWorkspace) -> f32 {
    match ws.tab {
        EfbTab::Route if lists_suggestions(ws) => ROUTE_ENTRY_H + SUGGESTIONS_H + ROUTE_ACTIONS_H,
        EfbTab::Route => ROUTE_ACTIONS_MIN_Y + ROUTE_ACTIONS_H,
        EfbTab::NavLog => NAVLOG_TOTAL_Y + 6.0,
        EfbTab::AdHocRwy => adhoc_presets::ADHOC_H,
        EfbTab::Presets => adhoc_presets::PRESETS_H,
    }
}

/// Whether the route tab lists places under its entry field.
fn lists_suggestions(ws: &EfbWorkspace) -> bool {
    ws.omni_focused || !ws.omni_query.is_empty()
}

fn attach_expanded_dock(
    chrome: &mut EfbChrome,
    ws: &EfbWorkspace,
    own_deg: [f64; 2],
    gs_kt: f64,
    catalog: &HubCatalog,
    surface: &WorldSurfaceHandle,
) {
    let [mx, my, _, mh] = chrome.map;
    let max_dx = (chrome.design[0] - DOCK_W - 8.0).max(8.0);
    let dx = (mx - DOCK_W - 8.0).clamp(8.0, max_dx);
    let top_y = (my - 52.0).max(8.0);
    let total_h = (my + mh + 8.0 - top_y)
        .min(chrome.design[1] - top_y - 8.0)
        .max(160.0);

    if !ws.dock_open {
        chrome.buttons.push(EfbButton {
            command: EfbCommand::Plan(EfbPlanAction::ToggleDock),
            rect: [dx.max(12.0), top_y + 4.0, 92.0, 22.0],
            label: "FMS PLANNER".to_owned(),
            active: false,
            tone: EfbButtonTone::Emerald,
        });
        return;
    }

    chrome.panels.push(EfbPanel {
        rect: [dx, top_y, DOCK_W, total_h],
        fill: Palette::CARD,
        edge: Some(Palette::EDGE),
    });
    layout_dock_header_and_tabs(chrome, ws, own_deg, gs_kt, [dx, top_y]);

    let dock = [dx, top_y, DOCK_W, total_h];
    let DockFoot { body, labels } = dock_foot(&ws.status_banner, dock, tab_height(ws));
    match ws.tab {
        EfbTab::Route => layout_route_tab(chrome, ws, own_deg, catalog, body),
        EfbTab::NavLog => layout_navlog_tab(chrome, ws, gs_kt, body),
        EfbTab::AdHocRwy => adhoc_presets::layout_adhoc_tab(chrome, ws, surface, body),
        EfbTab::Presets => adhoc_presets::layout_presets_tab(chrome, body),
    }

    chrome.labels.extend(labels);
}

fn layout_dock_header_and_tabs(
    chrome: &mut EfbChrome,
    ws: &EfbWorkspace,
    own_deg: [f64; 2],
    gs_kt: f64,
    [dx, top_y]: [f32; 2],
) {
    chrome.labels.push(EfbLabel {
        at: [dx + 8.0, top_y + 15.0],
        size: 9.8,
        color: Palette::TITLE,
        text: "EFB FMS".to_owned(),
        max_chars: 12,
    });
    let ap_on = ws.autopilot.is_engaged();
    chrome.buttons.push(EfbButton {
        command: EfbCommand::Plan(EfbPlanAction::ToggleAutopilot),
        rect: [dx + 74.0, top_y + 5.0, 86.0, 20.0],
        label: ws.autopilot.phase().badge().to_owned(),
        active: ap_on,
        tone: if ap_on {
            EfbButtonTone::Emerald
        } else {
            EfbButtonTone::Standard
        },
    });
    chrome.buttons.push(EfbButton::std_btn(
        EfbCommand::Plan(EfbPlanAction::ExportLink),
        [dx + 164.0, top_y + 5.0, 74.0, 20.0],
        "LINK V2",
        ws.last_exported_link.is_some(),
    ));
    chrome.buttons.push(EfbButton::std_btn(
        EfbCommand::Plan(EfbPlanAction::ToggleDock),
        [dx + 242.0, top_y + 5.0, 58.0, 20.0],
        "FOLD",
        false,
    ));

    let tab_y = top_y + 29.0;
    let tab_w = (DOCK_W - 16.0 - 9.0) / 4.0;
    for (idx, tab) in EfbTab::ALL.into_iter().enumerate() {
        let tx = dx + 8.0 + idx as f32 * (tab_w + 3.0);
        chrome.buttons.push(EfbButton::std_btn(
            EfbCommand::Plan(EfbPlanAction::SelectTab(tab)),
            [tx, tab_y, tab_w, 20.0],
            tab.label(),
            ws.tab == tab,
        ));
    }

    let sum_y = top_y + 53.0;
    chrome.panels.push(EfbPanel {
        rect: [dx + 8.0, sum_y, DOCK_W - 16.0, 22.0],
        fill: Palette::PANEL,
        edge: None,
    });
    let summary_line = match ws.active_summary(own_deg, gs_kt) {
        Some(s) => format!(
            "TO {}  {:03.0}T  {:.1}NM  XTK {:+.0}M  RNP {:.1}",
            s.to_ident, s.bearing_deg, s.distance_nm, s.cross_track_m, s.rnp_nm
        ),
        None => format!(
            "{} FIXES - SELECT PRESETS OR ADD WAYPOINTS",
            ws.tokens.len()
        ),
    };
    chrome.labels.push(EfbLabel {
        at: [dx + 13.0, sum_y + 11.0],
        size: 8.0,
        color: Palette::READOUT,
        text: summary_line,
        max_chars: 44,
    });
}

fn layout_route_tab(
    chrome: &mut EfbChrome,
    ws: &EfbWorkspace,
    own_deg: [f64; 2],
    catalog: &HubCatalog,
    [bx, by, bw, bh]: [f32; 4],
) {
    let cursor = if ws.omni_focused { "-" } else { "" };
    let prompt = if ws.omni_query.is_empty() && !ws.omni_focused {
        "TYPE ICAO/FIX (EFHF KREML ZMRS/15)".to_owned()
    } else {
        format!("ADD: {}{cursor}", ws.omni_query)
    };
    chrome.buttons.push(EfbButton {
        command: EfbCommand::Plan(EfbPlanAction::FocusOmni(!ws.omni_focused)),
        rect: [bx, by, bw - 48.0, 24.0],
        label: prompt,
        active: ws.omni_focused,
        tone: EfbButtonTone::Field,
    });
    chrome.buttons.push(EfbButton {
        command: EfbCommand::Plan(EfbPlanAction::SubmitOmni),
        rect: [bx + bw - 44.0, by, 44.0, 24.0],
        label: "ADD".to_owned(),
        active: !ws.omni_query.is_empty(),
        tone: EfbButtonTone::Emerald,
    });

    let mut y = by + ROUTE_ENTRY_H;
    if lists_suggestions(ws) {
        let items = autocomplete_candidates(&ws.omni_query, Some(own_deg), catalog, SUGGESTIONS);
        for (i, item) in items.iter().enumerate() {
            chrome.buttons.push(EfbButton {
                command: EfbCommand::Plan(EfbPlanAction::PickSuggestion(i)),
                rect: [bx, y, bw, 20.0],
                label: item.label.clone(),
                active: false,
                tone: if item.badge == ChipBadge::AdHocRunway {
                    EfbButtonTone::Emerald
                } else {
                    EfbButtonTone::Standard
                },
            });
            y += 22.0;
        }
        y += 2.0;
    }

    layout_route_chips_and_actions(chrome, ws, [bx, by, bw, bh], y);
}

fn layout_route_chips_and_actions(
    chrome: &mut EfbChrome,
    ws: &EfbWorkspace,
    [bx, by, bw, bh]: [f32; 4],
    chips_y: f32,
) {
    let act_y = by + (bh - ROUTE_ACTIONS_H).max(ROUTE_ACTIONS_MIN_Y);
    let avail_h = (act_y - 4.0 - chips_y).max(0.0);
    let chip_cols = 3usize;
    let max_rows = (((avail_h + 3.0) / 24.0).floor() as usize).min(5);
    let max_chips = max_rows.saturating_mul(chip_cols);
    let chip_w = (bw - 8.0) / 3.0;
    let total = ws.tokens.len();
    let active_leg = ws.active_leg_index();
    let start = ws
        .selected_chip
        .unwrap_or(active_leg)
        .saturating_sub(chip_cols * 2)
        .min(total.saturating_sub(max_chips));
    for (slot, (idx, tok)) in ws
        .tokens
        .iter()
        .enumerate()
        .skip(start)
        .take(max_chips)
        .enumerate()
    {
        let col = (slot % chip_cols) as f32;
        let row = (slot / chip_cols) as f32;
        let is_active_to = idx == active_leg.wrapping_add(1);
        let tone = if is_active_to || tok.hold.is_some() {
            EfbButtonTone::Amber
        } else if tok.badge() == ChipBadge::AdHocRunway {
            EfbButtonTone::Emerald
        } else {
            EfbButtonTone::Standard
        };
        chrome.buttons.push(EfbButton {
            command: EfbCommand::Plan(EfbPlanAction::SelectChip(idx)),
            rect: [
                bx + col * (chip_w + 4.0),
                chips_y + row * 24.0,
                chip_w,
                21.0,
            ],
            label: tok.chip_label(),
            active: ws.selected_chip == Some(idx),
            tone,
        });
    }
    layout_route_action_rows(chrome, ws, [bx, act_y, bw]);
}

fn layout_route_action_rows(chrome: &mut EfbChrome, ws: &EfbWorkspace, [bx, act_y, bw]: [f32; 3]) {
    let w5 = (bw - 16.0) / 5.0;
    for (i, (act, lbl, em)) in [
        (EfbPlanAction::DirectToSelected, "D-TO", true),
        (EfbPlanAction::MoveSelected(-1), "PREV", false),
        (EfbPlanAction::MoveSelected(1), "NEXT", false),
        (EfbPlanAction::CycleHoldSelected, "HOLD", false),
        (EfbPlanAction::CycleRunwaySelected, "RWY", false),
    ]
    .into_iter()
    .enumerate()
    {
        chrome.buttons.push(EfbButton {
            command: EfbCommand::Plan(act),
            rect: [bx + i as f32 * (w5 + 4.0), act_y, w5, 21.0],
            label: lbl.to_owned(),
            active: false,
            tone: if em {
                EfbButtonTone::Emerald
            } else {
                EfbButtonTone::Standard
            },
        });
    }
    for (i, (act, lbl)) in [
        (EfbPlanAction::AdjustAltSelected(5), "ALT+"),
        (EfbPlanAction::AdjustAltSelected(-5), "ALT-"),
        (EfbPlanAction::FocusSelectedOnMap, "GOTO"),
        (EfbPlanAction::DeleteSelected, "DEL"),
        (EfbPlanAction::UndoRoute, "UNDO"),
    ]
    .into_iter()
    .enumerate()
    {
        chrome.buttons.push(EfbButton::std_btn(
            EfbCommand::Plan(act),
            [bx + i as f32 * (w5 + 4.0), act_y + 25.0, w5, 21.0],
            lbl,
            false,
        ));
    }
    let half_w = (bw - 4.0) * 0.5;
    chrome.buttons.push(EfbButton::std_btn(
        EfbCommand::Plan(EfbPlanAction::ToggleMapClickInsert),
        [bx, act_y + 50.0, half_w, 20.0],
        if ws.map_click_insert {
            "MAP CLICK: +WPT"
        } else {
            "MAP CLICK: PAN"
        },
        ws.map_click_insert,
    ));
    chrome.buttons.push(EfbButton::std_btn(
        EfbCommand::Plan(EfbPlanAction::ClearRoute),
        [bx + half_w + 4.0, act_y + 50.0, half_w, 20.0],
        "CLEAR PLAN",
        false,
    ));
}

fn layout_navlog_tab(
    chrome: &mut EfbChrome,
    ws: &EfbWorkspace,
    gs_kt: f64,
    [bx, by, bw, _]: [f32; 4],
) {
    chrome.labels.push(EfbLabel {
        at: [bx + 4.0, by + 8.0],
        size: 8.0,
        color: Palette::HINT,
        text: "LEG              CRS   DIST   CUM    ETE   ALT".to_owned(),
        max_chars: 48,
    });
    let rows = ws.navlog_rows(gs_kt);
    let active_leg = ws.active_leg_index();
    let start = active_leg.saturating_sub(2);
    for (slot, row) in rows.iter().skip(start).take(12).enumerate() {
        let ry = by + 22.0 + slot as f32 * 24.0;
        let active = row.leg_index == active_leg;
        chrome.panels.push(EfbPanel {
            rect: [bx, ry, bw, 21.0],
            fill: if active {
                Palette::ACTIVE
            } else {
                Palette::PANEL
            },
            edge: None,
        });
        let mins = (row.ete_s / 60.0).round() as u32;
        let alt = row
            .altitude_ft
            .map_or_else(|| "----".to_owned(), |ft| format!("{ft:4}"));
        let line = format!(
            "{:<15} {:03.0}T {:5.1} {:5.0} {:3}M  {alt}",
            format!("{}-{}", row.from_ident, row.to_ident),
            row.course_true_deg,
            row.leg_nm,
            row.cumulative_nm,
            mins
        );
        chrome.labels.push(EfbLabel {
            at: [bx + 5.0, ry + 10.5],
            size: 7.8,
            color: if active {
                Palette::TITLE
            } else {
                Palette::LABEL
            },
            text: line,
            max_chars: 48,
        });
    }
    if let Some(last) = rows.last() {
        let tot_min = (rows.iter().map(|r| r.ete_s).sum::<f64>() / 60.0).round() as u32;
        chrome.labels.push(EfbLabel {
            at: [bx + 4.0, by + NAVLOG_TOTAL_Y],
            size: 8.8,
            color: Palette::READOUT,
            text: format!(
                "TOTAL {:.1} NM   ETE {}H{:02}M   GS {:.0} KT",
                last.cumulative_nm,
                tot_min / 60,
                tot_min % 60,
                gs_kt.max(40.0)
            ),
            max_chars: 46,
        });
    }
}
