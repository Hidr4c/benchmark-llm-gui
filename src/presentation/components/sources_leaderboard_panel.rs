use std::collections::{BTreeMap, BTreeSet, HashMap};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use crate::domain::model::ModelBenchmark;
use crate::domain::source_leaderboard::{
    annotate_board_metadata, build_fallback_pillar_leaderboards, SourceLeaderboard, SourceLeaderboardEntry,
    SourceLeaderboardsData,
};
use crate::domain::table_filter::{ColumnFilter, FilterOperator};
use crate::infrastructure::fetcher::helpers::normalize_arena_key;
use crate::presentation::components::detail_modal::handle_model_click;
use crate::presentation::components::table_filter_header::{
    active_filter_count, matches_indexed_filters, render_active_filters_chip, render_generic_header_cell,
    FilterHeaderCol,
};
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

#[derive(Clone, Default)]
struct SourceBoardUiState {
    search_query: String,
    category_filter: Option<String>,
    show_all_boards: bool,
    sort_col: usize,
    sort_asc: bool,
    filters: BTreeMap<usize, ColumnFilter>,
    last_board_id: String,
}

fn entry_col_value(e: &SourceLeaderboardEntry, col: usize) -> String {
    match col {
        0 => e.rank.to_string(),
        1 => e.model_name.clone(),
        2 => e.provider_or_org.clone().unwrap_or_default(),
        3 => format!("{:.2}", e.raw_score),
        4 => format!("{:.1}", e.normalized_score),
        5 => e.detail_note.clone().unwrap_or_default(),
        _ => String::new(),
    }
}

fn build_local_id_lookup(all_models: &[ModelBenchmark]) -> HashMap<String, String> {
    let mut map = HashMap::with_capacity(all_models.len() * 2);
    for m in all_models {
        let ki = normalize_arena_key(&m.id);
        let kn = normalize_arena_key(&m.name);
        if ki.len() >= 3 { map.entry(ki).or_insert_with(|| m.id.clone()); }
        if kn.len() >= 3 { map.entry(kn).or_insert_with(|| m.id.clone()); }
    }
    map
}

fn find_local_model_id<'a>(entry: &SourceLeaderboardEntry, lookup: &'a HashMap<String, String>) -> Option<&'a str> {
    if let Some(mid) = &entry.model_id {
        let km = normalize_arena_key(mid);
        if let Some(found) = lookup.get(&km) { return Some(found.as_str()); }
    }
    let kn = normalize_arena_key(&entry.model_name);
    lookup.get(&kn).map(|s| s.as_str())
}

pub fn render_sources_leaderboard_panel(
    ui: &mut egui::Ui,
    all_models: &[ModelBenchmark],
    source_boards: &SourceLeaderboardsData,
    selected_model_id: &mut Option<String>,
    selected_board_id: &mut Option<String>,
    lang: Language,
) {
    let eco = lang.eco();
    let is_fallback = source_boards.leaderboards.is_empty();
    let fallback_boards = if is_fallback {
        build_fallback_pillar_leaderboards(all_models)
    } else {
        Vec::new()
    };
    let boards: &[SourceLeaderboard] = if is_fallback { &fallback_boards } else { &source_boards.leaderboards };

    if boards.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(egui::RichText::new(eco.src_fallback_banner).color(ThemeTokens::TEXT_MUTED));
        });
        return;
    }

    let state_id = egui::Id::new("sources_leaderboard_ui_state");
    let mut state: SourceBoardUiState = ui.ctx().memory_mut(|m| m.data.get_temp(state_id)).unwrap_or_default();

    if is_fallback {
        ui.label(egui::RichText::new(eco.src_fallback_banner).size(11.5).color(ThemeTokens::WARNING));
        ui.add_space(4.0);
    }

    let has_core_boards = boards.iter().any(|b| b.is_core);
    if let Some(req_id) = selected_board_id.as_deref() {
        if boards.iter().any(|b| b.source_id == req_id && !b.is_core) {
            state.show_all_boards = true;
        }
    }
    let only_core = has_core_boards && !state.show_all_boards && state.search_query.trim().is_empty() && state.category_filter.is_none();
    let core_cnt = boards.iter().filter(|b| b.is_core).count();

    if has_core_boards {
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(!state.show_all_boards, format!("{} ({core_cnt})", eco.src_core_only)).clicked() {
                state.show_all_boards = false;
            }
            if ui.selectable_label(state.show_all_boards, format!("{} ({})", eco.src_all_boards, boards.len())).clicked() {
                state.show_all_boards = true;
            }
        });
        ui.add_space(4.0);
    }

    let scoped_boards: Vec<&SourceLeaderboard> = boards
        .iter()
        .filter(|b| !only_core || b.is_core)
        .collect();

    let cats: BTreeSet<&str> = scoped_boards.iter().map(|b| b.category.as_str()).collect();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
        if ui.selectable_label(state.category_filter.is_none(), format!("{} ({})", eco.src_all_cats, scoped_boards.len())).clicked() {
            state.category_filter = None;
        }
        for c in cats {
            let count = scoped_boards.iter().filter(|b| b.category == c).count();
            let active = state.category_filter.as_deref() == Some(c);
            if ui.selectable_label(active, format!("{c} ({count})")).clicked() {
                state.category_filter = Some(c.to_string());
            }
        }
    });
    ui.add_space(6.0);

    let q_low = state.search_query.trim().to_lowercase();
    let visible_boards: Vec<&SourceLeaderboard> = scoped_boards
        .into_iter()
        .filter(|b| state.category_filter.as_deref().is_none_or(|c| b.category == c))
        .filter(|b| q_low.is_empty() || b.source_name.to_lowercase().contains(&q_low) || b.category.to_lowercase().contains(&q_low))
        .collect();

    if selected_board_id.as_deref().is_none_or(|sid| !visible_boards.iter().any(|b| b.source_id == sid)) {
        *selected_board_id = visible_boards.first().map(|b| b.source_id.clone());
    }
    let active_board = selected_board_id.as_deref().and_then(|sid| visible_boards.iter().copied().find(|b| b.source_id == sid));
    if let Some(ab) = active_board {
        if state.last_board_id != ab.source_id {
            state.last_board_id = ab.source_id.clone();
            state.sort_col = 0;
            state.sort_asc = true;
            state.filters.clear();
        }
    }

    ui.horizontal(|ui| {
        // Left Sidebar: Source Picker (~300px)
        ui.vertical(|ui| {
            ui.set_width(305.0);
            ui.add_sized([295.0, 22.0], egui::TextEdit::singleline(&mut state.search_query)).on_hover_text(eco.src_search_tip);
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("src_boards_list").max_height(ui.available_height().max(320.0)).show(ui, |ui| {
                for b in &visible_boards {
                    let is_sel = selected_board_id.as_deref() == Some(b.source_id.as_str());
                    let label = format!("{} [{}]", b.source_name, b.entries.len());
                    if ui.selectable_label(is_sel, label).clicked() {
                        *selected_board_id = Some(b.source_id.clone());
                    }
                }
            });
        });

        ui.separator();

        // Right Pane: Individual Leaderboard Table
        ui.vertical(|ui| {
            let Some(board) = active_board else { return; };
            ui.horizontal_wrapped(|ui| {
                ui.heading(egui::RichText::new(&board.source_name).size(15.5).color(ThemeTokens::TEXT_PRIMARY).strong());
                ui.label(egui::RichText::new(format!("[{}]", board.category)).color(ThemeTokens::CYAN_EDGE).size(12.0));
                let dir = if board.lower_is_better { "v" } else { "^" };
                ui.label(egui::RichText::new(format!("{} ({}) | {} models", board.metric_name, dir, board.entries.len())).color(ThemeTokens::TEXT_SECONDARY).size(12.0));
                if !board.source_url.is_empty() && ui.button(lang.t().view_online).on_hover_text(&board.source_url).clicked() {
                    let _ = open::that(&board.source_url);
                }
                render_active_filters_chip(ui, &mut state.filters, lang);
            });
            let (fb_fr, fb_en, _) = annotate_board_metadata(&board.source_id, &board.category);
            let desc_txt = if lang == Language::French {
                if board.summary_fr.is_empty() { fb_fr } else { board.summary_fr.as_str() }
            } else if board.summary_en.is_empty() { fb_en } else { board.summary_en.as_str() };
            ui.label(egui::RichText::new(desc_txt).size(11.5).color(ThemeTokens::TEXT_SECONDARY));
            ui.add_space(4.0);

            let mut filtered_rows: Vec<&SourceLeaderboardEntry> = board.entries.iter()
                .filter(|e| matches_indexed_filters(&state.filters, |col| entry_col_value(e, col)))
                .collect();

            filtered_rows.sort_by(|a, b| {
                let ord = match state.sort_col {
                    0 => a.rank.cmp(&b.rank),
                    1 => a.model_name.to_lowercase().cmp(&b.model_name.to_lowercase()),
                    2 => a.provider_or_org.as_deref().unwrap_or("").to_lowercase().cmp(&b.provider_or_org.as_deref().unwrap_or("").to_lowercase()),
                    3 => a.raw_score.total_cmp(&b.raw_score),
                    4 => a.normalized_score.total_cmp(&b.normalized_score),
                    _ => a.detail_note.as_deref().unwrap_or("").cmp(b.detail_note.as_deref().unwrap_or("")),
                };
                if state.sort_asc { ord } else { ord.reverse() }
            });

            let lookup = build_local_id_lookup(all_models);
            let suggestions_fn = &mut |col: usize| -> Vec<String> {
                let mut set = BTreeSet::new();
                for e in &board.entries {
                    let val = entry_col_value(e, col);
                    if !val.trim().is_empty() { set.insert(val); }
                    if set.len() >= 150 { break; }
                }
                set.into_iter().collect()
            };

            let row_h = egui::TextStyle::Body.resolve(ui.style()).size + 12.0;
            egui::ScrollArea::horizontal().id_salt("src_board_hscroll").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_min_width(ui.available_width().max(760.0));
                TableBuilder::new(ui)
                    .id_salt(("src_board_tbl", &board.source_id))
                    .striped(true)
                    .resizable(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::exact(58.0))
                    .column(Column::initial(260.0).at_least(170.0).clip(true))
                    .column(Column::initial(135.0).at_least(95.0).clip(true))
                    .column(Column::initial(105.0).at_least(85.0))
                    .column(Column::initial(85.0).at_least(75.0))
                    .column(Column::remainder().at_least(180.0).clip(true))
                    .header(50.0, |mut h| {
                        let defs = [
                            FilterHeaderCol { col_idx: 0, label: eco.src_col_rank, sortable: true, default_asc: true, filterable: true, default_op: FilterOperator::GreaterEqual },
                            FilterHeaderCol::sortable(1, eco.src_col_model, true),
                            FilterHeaderCol::sortable(2, eco.src_col_org, true),
                            FilterHeaderCol { col_idx: 3, label: eco.src_col_raw, sortable: true, default_asc: board.lower_is_better, filterable: true, default_op: FilterOperator::GreaterEqual },
                            FilterHeaderCol { col_idx: 4, label: eco.src_col_norm, sortable: true, default_asc: false, filterable: true, default_op: FilterOperator::GreaterEqual },
                            FilterHeaderCol::filter_only(5, eco.src_col_notes),
                        ];
                        for col_def in defs {
                            h.col(|ui| {
                                render_generic_header_cell(
                                    ui, &format!("src_hdr_{}", board.source_id), col_def, 0, true,
                                    &mut state.sort_col, &mut state.sort_asc, &mut state.filters, lang, suggestions_fn,
                                );
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(row_h, filtered_rows.len(), |mut row| {
                            let entry = filtered_rows[row.index()];
                            let matched_id = find_local_model_id(entry, &lookup);
                            let is_sel = matched_id.is_some() && selected_model_id.as_deref() == matched_id;
                            row.set_selected(is_sel);

                            row.col(|ui| { ui.label(egui::RichText::new(format!("#{}", entry.rank)).strong()); });
                            row.col(|ui| {
                                if let Some(mid) = matched_id {
                                    let resp = ui.add(egui::Label::new(egui::RichText::new(&entry.model_name).color(ThemeTokens::CYAN_EDGE).strong()).sense(egui::Sense::click()))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(eco.sim_click_hint);
                                    handle_model_click(ui.ctx(), mid, resp.interact_pointer_pos(), resp.clicked(), resp.double_clicked(), selected_model_id);
                                } else {
                                    ui.label(egui::RichText::new(&entry.model_name).color(ThemeTokens::TEXT_PRIMARY));
                                }
                            });
                            row.col(|ui| {
                                ui.label(egui::RichText::new(entry.provider_or_org.as_deref().unwrap_or("-")).color(ThemeTokens::TEXT_SECONDARY));
                            });
                            row.col(|ui| {
                                let txt = if entry.unit_label == "ELO" { format!("{:.0}", entry.raw_score) } else { format!("{:.2} {}", entry.raw_score, entry.unit_label) };
                                ui.label(egui::RichText::new(txt).color(ThemeTokens::TEXT_PRIMARY).strong());
                            });
                            row.col(|ui| {
                                let c = if entry.normalized_score >= 78.0 { ThemeTokens::SUCCESS } else if entry.normalized_score >= 60.0 { ThemeTokens::CYAN_EDGE } else { ThemeTokens::TEXT_SECONDARY };
                                ui.label(egui::RichText::new(format!("{:.1}", entry.normalized_score)).color(c).strong());
                            });
                            row.col(|ui| {
                                ui.label(egui::RichText::new(entry.detail_note.as_deref().unwrap_or("-")).color(ThemeTokens::TEXT_MUTED).size(11.5));
                            });
                        });
                    });
            });

            if active_filter_count(&state.filters) > 0 && filtered_rows.is_empty() {
                ui.label(egui::RichText::new(lang.t().no_matching_models).color(ThemeTokens::WARNING));
            }
        });
    });

    ui.ctx().memory_mut(|m| m.data.insert_temp(state_id, state));
}
