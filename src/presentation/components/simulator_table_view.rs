use std::collections::BTreeMap;
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use crate::domain::model::{ModelBenchmark, SourceSelection};
use crate::domain::simulator::{HardwareRigConfig, RigSimulationResult};
use crate::domain::simulator_ranker::{
    rank_compatible_models, sort_simulated_entries, SimTableSort, SimulatedModelEntry,
};
use crate::domain::table_filter::ColumnFilter;
use crate::presentation::components::detail_modal::{handle_model_click, request_open_detail_modal};
use crate::presentation::components::table_filter_header::{
    matches_indexed_filters, render_active_filters_chip, render_generic_header_cell, FilterHeaderCol,
};
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

/// Renders the compatible models benchmark table inline inside the Simulator view.
/// Uses TableBuilder row-level click sensing so clicking anywhere on a row reliably inspects the model.
pub fn render_simulator_compatible_table(
    ui: &mut egui::Ui,
    config: &HardwareRigConfig,
    sim: &RigSimulationResult,
    all_models: &[ModelBenchmark],
    sources: &SourceSelection,
    selected_model_id: &mut Option<String>,
    lang: Language,
) {
    let eco = lang.eco();
    let is_fr = lang == Language::French;
    let sort_key = egui::Id::new("sim_inline_sort_col");
    let asc_key = egui::Id::new("sim_inline_sort_asc");
    let filter_key = egui::Id::new("sim_inline_col_filters");
    let dedup_key = egui::Id::new("sim_inline_dedup");

    let mut sort_col = ui.ctx().memory_mut(|m| m.data.get_temp::<usize>(sort_key)).unwrap_or(3);
    let mut sort_asc = ui.ctx().memory_mut(|m| m.data.get_temp::<bool>(asc_key)).unwrap_or(false);
    let mut col_filters = ui.ctx().memory_mut(|m| m.data.get_temp::<BTreeMap<usize, ColumnFilter>>(filter_key)).unwrap_or_default();
    let mut dedup = ui.ctx().memory_mut(|m| m.data.get_temp::<bool>(dedup_key)).unwrap_or(true);

    let dedup_sort = match sort_col {
        4 => SimTableSort::Coding,
        5 => SimTableSort::Agentic,
        7 => SimTableSort::Speed,
        6 => SimTableSort::Vram,
        99 => SimTableSort::Efficiency,
        _ => SimTableSort::Score,
    };

    let mut rows = rank_compatible_models(all_models, config, sim, sources, dedup_sort, dedup);
    sort_simulated_entries(&mut rows, sort_col, sort_asc, is_fr);
    let total_compatible = rows.len();

    let goal_key = egui::Id::new("sim_active_goal_v1");
    let active_goal = ui.ctx().memory_mut(|m| m.data.get_temp::<crate::domain::simulator_goal::SimGoal>(goal_key)).unwrap_or_default();
    if active_goal != crate::domain::simulator_goal::SimGoal::All {
        rows.retain(|r| all_models.iter().find(|m| m.id == r.id).is_some_and(|m| active_goal.matches_model(m)));
    }

    let rank_filtered = col_filters.get(&0).is_some_and(|f| f.active && !f.pattern.trim().is_empty());
    let filtered_rows: Vec<(usize, &SimulatedModelEntry)> = rows.iter().enumerate()
        .filter(|(idx, r)| matches_indexed_filters(&col_filters, |c| extract_sim_col(c, r, idx + 1, is_fr)))
        .collect();
    let row_count = rows.len();

    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_CARD)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::TEXT_MUTED))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("{} — {}", eco.sim_modal_title, active_goal.chip_label(is_fr))).strong().size(13.0).color(ThemeTokens::GOLD_5090));
                ui.label(
                    egui::RichText::new(format!("({} / {})", filtered_rows.len(), total_compatible))
                        .size(11.5)
                        .color(ThemeTokens::TEXT_MUTED),
                );
                ui.separator();
                let hint = eco.sim_click_hint;
                ui.label(egui::RichText::new(hint).size(11.0).color(ThemeTokens::TEXT_SECONDARY));
                if selected_model_id.is_some() {
                    if ui.small_button(egui::RichText::new(eco.sim_btn_open_detail).color(ThemeTokens::CYAN_EDGE)).clicked() {
                        request_open_detail_modal(ui.ctx());
                    }
                }
                render_active_filters_chip(ui, &mut col_filters, lang);
            });
            ui.add_space(3.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(eco.sim_modal_sort).size(11.5).strong().color(ThemeTokens::TEXT_MUTED));
                let quick_sorts = if is_fr {
                    [(3, false, "Score"), (4, false, "Code"), (5, false, "Agent"), (7, false, "Débit"), (6, true, "VRAM"), (99, false, "Efficience")]
                } else {
                    [(3, false, "Score"), (4, false, "Code"), (5, false, "Agent"), (7, false, "Speed"), (6, true, "VRAM"), (99, false, "Efficiency")]
                };
                for (col_id, def_asc, lbl) in quick_sorts {
                    if ui.selectable_label(sort_col == col_id, lbl).clicked() {
                        if sort_col == col_id { sort_asc = !sort_asc; }
                        else { sort_col = col_id; sort_asc = def_asc; }
                    }
                }
                ui.separator();
                ui.checkbox(&mut dedup, eco.sim_modal_dedup);
            });
            ui.add_space(4.0);

            if rows.is_empty() && active_goal == crate::domain::simulator_goal::SimGoal::All {
                ui.add_space(10.0);
                ui.label(egui::RichText::new(eco.sim_modal_empty).color(ThemeTokens::WARNING));
                return;
            }

            let unit_gb = if is_fr { "Go" } else { "GB" };
            let click_tip = eco.sim_click_hint;
            let ctx = ui.ctx().clone();
            let headers = [
                FilterHeaderCol::filter_only(0, "#"),
                FilterHeaderCol::sortable(1, "Model", true),
                FilterHeaderCol::sortable(2, eco.col_modality, true),
                FilterHeaderCol::sortable(3, "Score", false),
                FilterHeaderCol::sortable(4, "Code", false),
                FilterHeaderCol::sortable(5, "Agent", false),
                FilterHeaderCol::sortable(6, "VRAM", true),
                FilterHeaderCol::sortable(7, eco.sim_col_est_tps, false),
                FilterHeaderCol::sortable(8, eco.sim_col_fit, true),
            ];

            let viewport_h = ui.ctx().memory(|m| m.data.get_temp::<f32>(egui::Id::new("sim_viewport_h"))).unwrap_or(840.0);
            let body_h = (viewport_h * 0.23).clamp(185.0, 300.0);
            let tbl_w = ui.available_width();
            let fixed_w = 54.0 + 78.0 + 68.0 + 66.0 + 66.0 + 72.0 + 82.0 + 96.0 + 28.0;
            let model_w = (tbl_w - fixed_w).clamp(165.0, 340.0);

            ui.push_id("sim_inline_table_scope", |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("sim_inline_table_scroll")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        TableBuilder::new(ui)
                            .id_salt("sim_inline_table_builder")
                            .auto_shrink([false, true])
                            .striped(true)
                            .resizable(true)
                            .min_scrolled_height(body_h)
                            .max_scroll_height(body_h)
                            .column(Column::exact(54.0).clip(true))
                            .column(Column::initial(model_w).at_least(165.0).clip(true))
                            .column(Column::initial(78.0).at_least(68.0).clip(true))
                            .column(Column::initial(68.0).at_least(56.0).clip(true))
                            .column(Column::initial(66.0).at_least(54.0).clip(true))
                            .column(Column::initial(66.0).at_least(54.0).clip(true))
                            .column(Column::initial(72.0).at_least(60.0).clip(true))
                            .column(Column::initial(82.0).at_least(68.0).clip(true))
                            .column(Column::remainder().at_least(115.0).clip(true))
                        .header(50.0, |mut h| {
                            for col in headers {
                                h.col(|ui| {
                                    render_generic_header_cell(
                                        ui, "sim_inline_hdr", col, 3, false,
                                        &mut sort_col, &mut sort_asc, &mut col_filters, lang,
                                        &mut |c_idx| collect_sim_suggestions(c_idx, &rows, row_count, is_fr),
                                    );
                                });
                            }
                        })
                        .body(|mut body| {
                            if filtered_rows.is_empty() {
                                body.row(44.0, |mut row| {
                                    row.col(|_| {});
                                    row.col(|ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(lang.t().no_matching_models).color(ThemeTokens::TEXT_MUTED));
                                            if ui.small_button(lang.t().reset_filters).clicked() {
                                                col_filters.clear();
                                            }
                                        });
                                    });
                                });
                            } else {
                                body.rows(25.0, filtered_rows.len(), |mut row| {
                                    let i = row.index();
                                    let (orig_idx, r) = filtered_rows[i];
                                    let disp_rank = if rank_filtered { orig_idx + 1 } else { i + 1 };
                                    let is_sel = selected_model_id.as_deref() == Some(&r.id);
                                    row.set_selected(is_sel);
                                    let (cr, cg, cb) = r.fit_status.color_rgb();
                                    let rank_col = if disp_rank == 1 { ThemeTokens::GOLD_5090 } else if disp_rank <= 3 { ThemeTokens::CYAN_EDGE } else { ThemeTokens::TEXT_MUTED };
                                    let name_col = if is_sel { ThemeTokens::GOLD_5090 } else { ThemeTokens::TEXT_PRIMARY };

                                    let mut clicked_row = false;
                                    let mut dbl_row = false;
                                    let mut hit_pos = None;
                                    let r_lbl = if disp_rank == 1 && !rank_filtered { format!("★ #{disp_rank}") } else { format!("#{disp_rank}") };
                                    for c in [
                                        cell_col(&mut row, click_tip, |ui| { ui.label(egui::RichText::new(&r_lbl).strong().color(rank_col)); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(egui::RichText::new(&r.name).strong().color(name_col)); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(egui::RichText::new(r.modality_tag).size(11.0).color(ThemeTokens::TEXT_SECONDARY)); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(egui::RichText::new(format!("{:.1}", r.score)).strong().color(ThemeTokens::SUCCESS)); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(r.coding.map_or("-".into(), |v| format!("{v:.0}"))); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(r.agentic.map_or("-".into(), |v| format!("{v:.0}"))); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(format!("{:.1} {unit_gb}", r.vram_rec_gb)); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(format!("{:.0} t/s", r.est_tps)); }),
                                        cell_col(&mut row, click_tip, |ui| { ui.label(egui::RichText::new(r.fit_status.label(is_fr)).color(egui::Color32::from_rgb(cr, cg, cb)).size(11.0)); }),
                                    ] {
                                        clicked_row |= c.0;
                                        dbl_row |= c.1;
                                        if c.0 || c.1 { hit_pos = c.2; }
                                    }

                                    handle_model_click(&ctx, &r.id, hit_pos, clicked_row, dbl_row, selected_model_id);
                                });
                            }
                        });
                });
            });
        });

    ui.ctx().memory_mut(|m| {
        m.data.insert_temp(sort_key, sort_col);
        m.data.insert_temp(asc_key, sort_asc);
        m.data.insert_temp(filter_key, col_filters);
        m.data.insert_temp(dedup_key, dedup);
    });
}

fn cell_col(
    row: &mut egui_extras::TableRow<'_, '_>,
    click_tip: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> (bool, bool, Option<egui::Pos2>) {
    let mut clicked = false;
    let mut double_clicked = false;
    let mut pos = None;
    row.col(|ui| {
        add_contents(ui);
        let gapless = ui.max_rect().expand2(egui::vec2(ui.spacing().item_spacing.x * 0.5, 0.0));
        let hit = ui.interact(gapless, ui.id().with("cell_hit"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(click_tip);
        clicked = hit.clicked();
        double_clicked = hit.double_clicked();
        pos = hit.interact_pointer_pos();
    });
    (clicked, double_clicked, pos)
}

fn collect_sim_suggestions(col_idx: usize, rows: &[SimulatedModelEntry], row_count: usize, is_fr: bool) -> Vec<String> {
    match col_idx {
        0 => (1..=row_count.min(200)).map(|i| format!("#{i}")).collect(),
        1 => rows.iter().map(|r| r.name.clone()).collect(),
        _ => rows.iter().enumerate().map(|(i, r)| extract_sim_col(col_idx, r, i + 1, is_fr)).collect(),
    }
}

fn extract_sim_col(col_idx: usize, r: &SimulatedModelEntry, orig_rank: usize, is_fr: bool) -> String {
    match col_idx {
        0 => format!("#{orig_rank}"),
        1 => format!("{} {}", r.name, r.family),
        2 => r.modality_tag.into(),
        3 => format!("{:.1}", r.score),
        4 => r.coding.map_or_else(|| "-".into(), |v| format!("{v:.1}")),
        5 => r.agentic.map_or_else(|| "-".into(), |v| format!("{v:.1}")),
        6 => format!("{:.1}", r.vram_rec_gb),
        7 => format!("{:.0}", r.est_tps),
        8 => r.fit_status.label(is_fr).into(),
        _ => String::new(),
    }
}
