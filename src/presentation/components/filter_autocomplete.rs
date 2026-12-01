use std::collections::{BTreeMap, HashSet};
use eframe::egui;
use crate::domain::table_filter::ColumnFilter;
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

const ACTIVE_POPUP_KEY: &str = "header_filter_active_popup_v1";

/// Normalizes, deduplicates, and sorts column values (numerically if numeric, otherwise alphabetically).
pub fn normalize_suggestions(raw: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for entry in raw {
        let trimmed = entry.trim();
        if trimmed.is_empty() || trimmed == "-" {
            continue;
        }
        let low = trimmed.to_lowercase();
        if seen.insert(low) {
            items.push(trimmed.to_string());
        }
    }

    let all_numeric = !items.is_empty() && items.iter().all(|s| parse_sort_num(s).is_some());
    if all_numeric {
        items.sort_by(|a, b| {
            let na = parse_sort_num(a).unwrap_or(0.0);
            let nb = parse_sort_num(b).unwrap_or(0.0);
            na.total_cmp(&nb).then_with(|| a.cmp(b))
        });
    } else {
        items.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b)));
    }
    items
}

fn parse_sort_num(s: &str) -> Option<f32> {
    let cleaned = s
        .trim()
        .trim_start_matches(['#', '$'])
        .trim_end_matches(['%', 'k', 'M'])
        .replace("Go", "")
        .replace("GB", "")
        .replace("t/s", "")
        .replace("pts", "")
        .replace('€', "");
    let t = cleaned.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<f32>().ok()
}

fn strip_operator_prefix(pattern: &str) -> (&str, Option<&'static str>) {
    let t = pattern.trim();
    for prefix in ["<=", ">=", "!~", "<", ">", "="] {
        if let Some(rest) = t.strip_prefix(prefix) {
            return (rest.trim(), Some(prefix));
        }
    }
    (t, None)
}

/// Renders an interactive matching-value dropdown beneath any focused or edited column filter input.
#[allow(clippy::too_many_arguments)]
pub fn render_filter_autocomplete(
    ui: &mut egui::Ui,
    id_salt: egui::Id,
    txt_id: egui::Id,
    row_rect: egui::Rect,
    text_edit: &egui::Response,
    cf: &mut ColumnFilter,
    lang: Language,
    collect_suggestions: &mut dyn FnMut() -> Vec<String>,
) {
    let ctx = ui.ctx().clone();
    let mem_id = egui::Id::new(ACTIVE_POPUP_KEY);
    let mut active_id = ctx.memory_mut(|m| m.data.get_temp::<Option<egui::Id>>(mem_id)).unwrap_or(None);

    let mut just_opened = false;
    if text_edit.gained_focus() || text_edit.changed() || text_edit.clicked() {
        if active_id != Some(id_salt) {
            just_opened = true;
            ctx.request_repaint();
        }
        active_id = Some(id_salt);
    }

    if active_id != Some(id_salt) {
        return;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.memory_mut(|m| {
            m.data.insert_temp(mem_id, Option::<egui::Id>::None);
            m.surrender_focus(txt_id);
        });
        return;
    }

    let (query, prefix) = strip_operator_prefix(&cf.pattern);
    let q_low = query.to_lowercase();
    let all_items = normalize_suggestions(collect_suggestions());
    let matching: Vec<String> = if q_low.is_empty() {
        all_items
    } else {
        all_items
            .into_iter()
            .filter(|v| v.to_lowercase().contains(&q_low))
            .collect()
    };

    let is_fr = lang == Language::French;
    let screen = ctx.screen_rect();
    let popup_w = row_rect.width().max(220.0).min(360.0).min((screen.width() - 16.0).max(160.0));
    let popup_x = row_rect.left().min(screen.right() - popup_w - 8.0).max(8.0);
    let space_below = (screen.bottom() - row_rect.bottom() - 8.0).max(0.0);
    let open_above = space_below < 150.0 && row_rect.top() > screen.center().y;
    let (pivot, anchor_y) = if open_above {
        (egui::Align2::LEFT_BOTTOM, (row_rect.top() - 2.0).max(40.0))
    } else {
        (egui::Align2::LEFT_TOP, (row_rect.bottom() + 2.0).min(screen.bottom() - 60.0))
    };

    let area_resp = egui::Area::new(id_salt.with("auto_popup"))
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(egui::pos2(popup_x, anchor_y))
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(ThemeTokens::BG_PANEL)
                .stroke(egui::Stroke::new(1.2, ThemeTokens::CYAN_EDGE))
                .inner_margin(6.0)
                .show(ui, |ui| {
                    ui.set_min_width(popup_w);
                    ui.set_max_width(popup_w + 60.0);
                    let hdr = if is_fr {
                        format!("{} valeur(s) (cliquer pour filtrer)", matching.len())
                    } else {
                        format!("{} value(s) (click to filter)", matching.len())
                    };
                    ui.label(egui::RichText::new(hdr).size(10.5).color(ThemeTokens::TEXT_MUTED));
                    ui.separator();

                    egui::ScrollArea::vertical()
                        .id_salt(id_salt.with("auto_scroll"))
                        .max_height(220.0)
                        .show(ui, |ui| {
                            if matching.is_empty() {
                                let msg = if is_fr { "Aucune valeur correspondante." } else { "No matching value." };
                                ui.label(egui::RichText::new(msg).color(ThemeTokens::TEXT_MUTED).size(11.0));
                            } else {
                                for val in matching.iter().take(150) {
                                    let is_cur = cf.active && cf.pattern.trim().eq_ignore_ascii_case(val);
                                    if ui.selectable_label(is_cur, egui::RichText::new(val).size(11.5)).clicked() {
                                        cf.pattern = match prefix {
                                            Some(p) => format!("{p}{val}"),
                                            None => val.clone(),
                                        };
                                        cf.active = !cf.pattern.trim().is_empty();
                                        active_id = None;
                                        ctx.memory_mut(|m| m.surrender_focus(txt_id));
                                    }
                                }
                            }
                        });
                });
        });

    let pointer_down = ctx.input(|i| i.pointer.any_pressed());
    if !just_opened && pointer_down {
        if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
            if !row_rect.contains(pos) && !area_resp.response.rect.contains(pos) {
                active_id = None;
                ctx.memory_mut(|m| m.surrender_focus(txt_id));
            }
        }
    }

    ctx.memory_mut(|m| m.data.insert_temp(mem_id, active_id));
}

/// Counts how many columns currently have a non-empty active filter.
pub fn active_filter_count(filters: &BTreeMap<usize, ColumnFilter>) -> usize {
    filters.values().filter(|f| f.active && !f.pattern.trim().is_empty()).count()
}

/// Evaluates all active column filters lazily, avoiding allocations when no filter is active.
pub fn matches_indexed_filters<F>(filters: &BTreeMap<usize, ColumnFilter>, mut extract_col: F) -> bool
where
    F: FnMut(usize) -> String,
{
    for (&col_idx, cf) in filters {
        if cf.active && !cf.pattern.trim().is_empty() {
            let val = extract_col(col_idx);
            if !cf.matches(&val) {
                return false;
            }
        }
    }
    true
}

/// Renders a compact clear-all badge when one or more column filters are active.
pub fn render_active_filters_chip(
    ui: &mut egui::Ui,
    filters: &mut BTreeMap<usize, ColumnFilter>,
    lang: Language,
) {
    let count = active_filter_count(filters);
    if count == 0 {
        return;
    }
    let lbl = if lang == Language::French {
        format!("Filtres colonnes ({count}) [X]")
    } else {
        format!("Column filters ({count}) [X]")
    };
    if ui.small_button(egui::RichText::new(lbl).color(ThemeTokens::CYAN_EDGE).strong()).clicked() {
        filters.clear();
    }
}
