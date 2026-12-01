use std::collections::BTreeMap;
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use crate::domain::harness::HarnessSnapshotData;
use crate::domain::harness_theme::HarnessTheme;
use crate::domain::model::ModelBenchmark;
use crate::domain::runtime::LocalRuntimeProfile;
use crate::domain::simulator::HardwareRigConfig;
use crate::domain::simulator_ecosystem::{
    recommend_harnesses_for_goal, HarnessMatchKind, SimHarnessMatch,
};
use crate::domain::simulator_goal::SimGoal;
use crate::domain::table_filter::ColumnFilter;
use crate::presentation::components::simulator_runtime_table::render_best_runtimes_card;
use crate::presentation::components::table_filter_header::{
    matches_indexed_filters, render_active_filters_chip, render_generic_header_cell, FilterHeaderCol,
};
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

/// Renders the two supplemental Simulator tables: Best Harnesses & Best Local Software
/// tailored dynamically to the simulated hardware rig and currently selected model.
pub fn render_simulator_eco_tables(
    ui: &mut egui::Ui,
    config: &HardwareRigConfig,
    selected_model: Option<&ModelBenchmark>,
    harnesses: &HarnessSnapshotData,
    runtimes: &[LocalRuntimeProfile],
    is_eco_syncing: bool,
    on_eco_sync: &mut bool,
    lang: Language,
) {
    let eco = lang.eco();
    let is_fr = lang == Language::French;

    if harnesses.profiles.is_empty() && runtimes.is_empty() {
        egui::Frame::group(ui.style())
            .fill(ThemeTokens::BG_CARD)
            .stroke(egui::Stroke::new(1.0, ThemeTokens::TEXT_MUTED))
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(eco.sim_eco_sync_needed).color(ThemeTokens::GOLD_5090));
                    if !is_eco_syncing && ui.button(egui::RichText::new(eco.harn_btn_sync).strong().color(ThemeTokens::CYAN_EDGE)).clicked() {
                        *on_eco_sync = true;
                    }
                });
            });
        return;
    }

    let side_by_side = ui.available_width() >= 1320.0;
    let remaining_h = ui.ctx().memory(|m| m.data.get_temp::<f32>(egui::Id::new("sim_eco_remaining_h"))).unwrap_or(320.0);
    let body_h = if side_by_side {
        (remaining_h - 86.0).clamp(240.0, 640.0)
    } else if remaining_h >= 620.0 {
        ((remaining_h - 190.0) * 0.5).clamp(240.0, 480.0)
    } else {
        250.0
    };

    if side_by_side {
        ui.columns(2, |cols| {
            cols[0].push_id("sim_eco_col_harnesses", |ui| {
                render_best_harnesses_card(ui, config, selected_model, harnesses, body_h, is_eco_syncing, on_eco_sync, is_fr, lang);
            });
            cols[1].push_id("sim_eco_col_runtimes", |ui| {
                render_best_runtimes_card(ui, config, selected_model, runtimes, body_h, is_fr, lang);
            });
        });
    } else {
        ui.push_id("sim_eco_col_harnesses_v", |ui| {
            render_best_harnesses_card(ui, config, selected_model, harnesses, body_h, is_eco_syncing, on_eco_sync, is_fr, lang);
        });
        ui.add_space(8.0);
        ui.push_id("sim_eco_col_runtimes_v", |ui| {
            render_best_runtimes_card(ui, config, selected_model, runtimes, body_h, is_fr, lang);
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn render_best_harnesses_card(
    ui: &mut egui::Ui,
    config: &HardwareRigConfig,
    selected_model: Option<&ModelBenchmark>,
    harnesses: &HarnessSnapshotData,
    body_h: f32,
    is_eco_syncing: bool,
    on_eco_sync: &mut bool,
    is_fr: bool,
    lang: Language,
) {
    let eco = lang.eco();
    let sort_id = egui::Id::new("sim_eco_harn_sort");
    let asc_id = egui::Id::new("sim_eco_harn_asc");
    let filt_id = egui::Id::new("sim_eco_harn_filters");
    let mut sort_col = ui.ctx().memory_mut(|m| m.data.get_temp::<usize>(sort_id)).unwrap_or(0);
    let mut sort_asc = ui.ctx().memory_mut(|m| m.data.get_temp::<bool>(asc_id)).unwrap_or(true);
    let mut col_filters = ui.ctx().memory_mut(|m| m.data.get_temp::<BTreeMap<usize, ColumnFilter>>(filt_id)).unwrap_or_default();

    let goal = ui.ctx().memory_mut(|m| m.data.get_temp::<SimGoal>(egui::Id::new("sim_active_goal_v1"))).unwrap_or_default();
    let target_theme = goal.harness_theme().unwrap_or_else(|| {
        selected_model.map_or(HarnessTheme::DevCoding, |m| HarnessTheme::from_model_context(m.modality, m.specialty))
    });
    let has_exact_theme = harnesses.profiles.iter().any(|p| p.theme == target_theme);
    let mut matches = recommend_harnesses_for_goal(harnesses, selected_model, config, goal.harness_theme());
    sort_harness_matches(&mut matches, sort_col, sort_asc, is_fr);

    let filtered: Vec<(usize, &SimHarnessMatch)> = matches.iter().enumerate()
        .filter(|(idx, m)| matches_indexed_filters(&col_filters, |c| extract_harn_col(c, m, idx + 1, is_fr)))
        .collect();

    let card_w = (ui.available_width() - 20.0).max(240.0);
    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_CARD)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::CYAN_EDGE))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_width(card_w);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(eco.sim_eco_harnesses_title).strong().size(12.5).color(ThemeTokens::CYAN_EDGE));
                ui.label(egui::RichText::new(format!("[{}] {}", target_theme.short_tag(), selected_model.map_or("-", |m| m.name.as_str()))).size(11.0).color(ThemeTokens::harness_theme_color(target_theme)).strong());
                if (!has_exact_theme || harnesses.profiles.is_empty()) && !is_eco_syncing {
                    let sync_lbl = if is_fr { "Synchroniser Harnais" } else { "Sync Harnesses" };
                    if ui.small_button(egui::RichText::new(sync_lbl).color(ThemeTokens::GOLD_5090).strong()).clicked() {
                        *on_eco_sync = true;
                    }
                }
                render_active_filters_chip(ui, &mut col_filters, lang);
            });
            ui.add_space(4.0);

            let headers = [
                FilterHeaderCol::sortable(0, "#", true),
                FilterHeaderCol::sortable(1, if is_fr { "Harnais" } else { "Harness" }, true),
                FilterHeaderCol::sortable(2, eco.sim_eco_col_theme, true),
                FilterHeaderCol::sortable(3, eco.sim_eco_col_model_score, false),
                FilterHeaderCol::sortable(4, eco.sim_eco_col_suite, true),
                FilterHeaderCol::sortable(5, "Stars", false),
                FilterHeaderCol::static_col(6, "GitHub"),
            ];

            let tbl_w = ui.available_width();
            let fixed = 34.0 + 54.0 + 58.0 + 50.0 + 58.0 + 58.0;
            let flex = (tbl_w - fixed).max(180.0);
            let name_w = (flex * 0.52).max(95.0);
            let suite_min = (flex - name_w).max(85.0);

            ui.push_id("sim_eco_harn_tbl_scope", |ui| {
                TableBuilder::new(ui)
                    .id_salt("sim_eco_harn_tbl")
                    .auto_shrink([false, true])
                    .striped(true)
                    .resizable(true)
                    .min_scrolled_height(body_h)
                    .max_scroll_height(body_h)
                    .column(Column::exact(34.0).clip(true))
                    .column(Column::initial(name_w).at_least(95.0).clip(true))
                    .column(Column::exact(54.0).clip(true))
                    .column(Column::exact(58.0).clip(true))
                    .column(Column::remainder().at_least(suite_min.min(90.0)).clip(true))
                    .column(Column::exact(50.0).clip(true))
                    .column(Column::exact(58.0).clip(true))
                            .header(46.0, |mut h| {
                                for col in headers {
                                    h.col(|ui| {
                                        render_generic_header_cell(
                                            ui, "sim_eco_h_hdr", col, 0, true,
                                            &mut sort_col, &mut sort_asc, &mut col_filters, lang,
                                            &mut |c_idx| collect_harn_suggestions(c_idx, &matches, is_fr),
                                        );
                                    });
                                }
                            })
                            .body(|mut body| {
                                if filtered.is_empty() {
                                    body.row(38.0, |mut row| {
                                        row.col(|_| {});
                                        row.col(|ui| {
                                            ui.label(egui::RichText::new(eco.sim_eco_sync_needed).size(11.0).color(ThemeTokens::TEXT_MUTED));
                                        });
                                    });
                                } else {
                                    body.rows(24.0, filtered.len(), |mut row| {
                                        let (orig_idx, item) = filtered[row.index()];
                                        let rank = row.index() + 1;
                                        let rank_col = if orig_idx == 0 { ThemeTokens::GOLD_5090 } else { ThemeTokens::TEXT_MUTED };
                                        row.col(|ui| { ui.label(egui::RichText::new(format!("#{rank}")).strong().color(rank_col)); });
                                        row.col(|ui| {
                                            let name_col = if item.match_kind == HarnessMatchKind::DirectModelRun { ThemeTokens::GOLD_5090 } else { ThemeTokens::CYAN_EDGE };
                                            ui.label(egui::RichText::new(&item.profile.name).strong().color(name_col))
                                                .on_hover_text(&item.profile.description);
                                        });
                                        row.col(|ui| {
                                            ui.label(egui::RichText::new(item.profile.theme.short_tag()).size(10.5).strong().color(ThemeTokens::harness_theme_color(item.profile.theme)))
                                                .on_hover_text(item.profile.theme.label(is_fr));
                                        });
                                        row.col(|ui| {
                                            if let Some(sc) = item.model_score_pct {
                                                let col = if item.match_kind == HarnessMatchKind::DirectModelRun { ThemeTokens::SUCCESS } else { ThemeTokens::TEXT_PRIMARY };
                                                ui.label(egui::RichText::new(format!("{sc:.1}%")).strong().color(col));
                                            } else {
                                                ui.label(egui::RichText::new("-").color(ThemeTokens::TEXT_MUTED));
                                            }
                                        });
                                        row.col(|ui| {
                                            let lbl = item.matched_model_label.as_ref().map_or_else(|| item.suite_label.clone(), |ml| format!("{} ({ml})", item.suite_label));
                                            ui.label(egui::RichText::new(lbl).size(10.5).color(ThemeTokens::TEXT_SECONDARY));
                                        });
                                        row.col(|ui| {
                                            if item.profile.stars > 0 { ui.label(egui::RichText::new(format!("{:.1}k", item.profile.stars as f32 / 1000.0)).color(ThemeTokens::GOLD_5090)); }
                                            else { ui.label("-"); }
                                        });
                                        row.col(|ui| {
                                            if ui.small_button(if is_fr { "Ouvrir" } else { "Open" }).clicked() { let _ = open::that(&item.profile.url); }
                                        });
                                    });
                                }
                            });
            });
        });

    ui.ctx().memory_mut(|m| {
        m.data.insert_temp(sort_id, sort_col);
        m.data.insert_temp(asc_id, sort_asc);
        m.data.insert_temp(filt_id, col_filters);
    });
}

fn sort_harness_matches(rows: &mut [SimHarnessMatch], col: usize, asc: bool, is_fr: bool) {
    if col == 0 && asc { return; }
    rows.sort_by(|a, b| {
        let ord = match col {
            0 => b.relevance_score.total_cmp(&a.relevance_score),
            1 => {
                let c = a.profile.name.to_lowercase().cmp(&b.profile.name.to_lowercase());
                if asc { c } else { c.reverse() }
            }
            2 => {
                let c = a.profile.theme.label(is_fr).cmp(b.profile.theme.label(is_fr));
                if asc { c } else { c.reverse() }
            }
            3 => match (a.model_score_pct, b.model_score_pct) {
                (Some(x), Some(y)) => if asc { x.total_cmp(&y) } else { y.total_cmp(&x) },
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            },
            4 => {
                let c = a.suite_label.to_lowercase().cmp(&b.suite_label.to_lowercase());
                if asc { c } else { c.reverse() }
            }
            5 => {
                let c = a.profile.stars.cmp(&b.profile.stars);
                if asc { c } else { c.reverse() }
            }
            _ => b.relevance_score.total_cmp(&a.relevance_score),
        };
        ord.then_with(|| a.profile.name.to_lowercase().cmp(&b.profile.name.to_lowercase()))
    });
}

fn collect_harn_suggestions(col: usize, rows: &[SimHarnessMatch], is_fr: bool) -> Vec<String> {
    match col {
        0 => (1..=rows.len().min(200)).map(|i| format!("#{i}")).collect(),
        1 => rows.iter().map(|m| m.profile.name.clone()).collect(),
        4 => rows.iter().map(|m| m.suite_label.clone()).collect(),
        _ => rows.iter().enumerate().map(|(i, m)| extract_harn_col(col, m, i + 1, is_fr)).collect(),
    }
}

fn extract_harn_col(col: usize, m: &SimHarnessMatch, rank: usize, is_fr: bool) -> String {
    match col {
        0 => format!("#{rank}"),
        1 => format!("{} {} {}", m.profile.name, m.profile.org, m.profile.description),
        2 => format!("{} {}", m.profile.theme.short_tag(), m.profile.theme.label(is_fr)),
        3 => m.model_score_pct.map_or_else(|| "-".into(), |s| format!("{s:.1}")),
        4 => format!("{} {}", m.suite_label, m.matched_model_label.as_deref().unwrap_or("")),
        5 => m.profile.stars.to_string(),
        _ => String::new(),
    }
}
