use std::collections::BTreeMap;
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use crate::domain::model::ModelBenchmark;
use crate::domain::runtime::LocalRuntimeProfile;
use crate::domain::simulator::HardwareRigConfig;
use crate::domain::simulator_ecosystem::{recommend_runtimes_for_goal, SimRuntimeMatch};
use crate::domain::simulator_goal::SimGoal;
use crate::domain::table_filter::ColumnFilter;
use crate::presentation::components::table_filter_header::{
    matches_indexed_filters, render_active_filters_chip, render_generic_header_cell, FilterHeaderCol,
};
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

/// Renders the Simulator Best Local Software table tailored to simulated hardware + selected model.
pub fn render_best_runtimes_card(
    ui: &mut egui::Ui,
    config: &HardwareRigConfig,
    selected_model: Option<&ModelBenchmark>,
    runtimes: &[LocalRuntimeProfile],
    is_fr: bool,
    lang: Language,
) {
    let eco = lang.eco();
    let sort_id = egui::Id::new("sim_eco_run_sort");
    let asc_id = egui::Id::new("sim_eco_run_asc");
    let filt_id = egui::Id::new("sim_eco_run_filters");
    let copied_id = egui::Id::new("sim_eco_run_copied");
    let mut sort_col = ui.ctx().memory_mut(|m| m.data.get_temp::<usize>(sort_id)).unwrap_or(0);
    let mut sort_asc = ui.ctx().memory_mut(|m| m.data.get_temp::<bool>(asc_id)).unwrap_or(true);
    let mut col_filters = ui.ctx().memory_mut(|m| m.data.get_temp::<BTreeMap<usize, ColumnFilter>>(filt_id)).unwrap_or_default();
    let mut copied_name = ui.ctx().memory_mut(|m| m.data.get_temp::<String>(copied_id)).unwrap_or_default();

    let goal = ui.ctx().memory_mut(|m| m.data.get_temp::<SimGoal>(egui::Id::new("sim_active_goal_v1"))).unwrap_or_default();
    let mut matches = recommend_runtimes_for_goal(runtimes, selected_model, config, goal.target_modality());
    sort_runtime_matches(&mut matches, sort_col, sort_asc, is_fr);

    let filtered: Vec<(usize, &SimRuntimeMatch)> = matches.iter().enumerate()
        .filter(|(idx, m)| matches_indexed_filters(&col_filters, |c| extract_run_col(c, m, idx + 1, is_fr)))
        .collect();

    let card_w = (ui.available_width() - 4.0).max(260.0);
    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_CARD)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::SUCCESS))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_width((card_w - 16.0).max(240.0));
            ui.set_min_height(225.0);
            ui.horizontal_wrapped(|ui| {
                let unit = if is_fr { "Go" } else { "GB" };
                let rig_badge = if config.vram_gb <= 0.05 {
                    format!("CPU | RAM {:.0} {unit}", config.ram_gb)
                } else {
                    format!("GPU {:.0} {unit} VRAM | RAM {:.0} {unit}", config.vram_gb, config.ram_gb)
                };
                ui.label(egui::RichText::new(eco.sim_eco_runtimes_title).strong().size(12.5).color(ThemeTokens::SUCCESS));
                ui.label(egui::RichText::new(rig_badge).size(11.0).color(ThemeTokens::GOLD_5090).strong());
                render_active_filters_chip(ui, &mut col_filters, lang);
            });
            ui.add_space(4.0);

            let headers = [
                FilterHeaderCol::sortable(0, "#", true),
                FilterHeaderCol::sortable(1, eco.sim_eco_col_software, true),
                FilterHeaderCol::sortable(2, eco.sim_eco_col_fit, true),
                FilterHeaderCol::sortable(3, eco.sim_eco_col_rating, false),
                FilterHeaderCol::sortable(4, "tok/s", false),
                FilterHeaderCol::sortable(5, eco.sim_eco_col_backends, true),
                FilterHeaderCol::static_col(6, "Action"),
            ];

            ui.push_id("sim_eco_run_tbl_scope", |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("sim_eco_run_hscroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        TableBuilder::new(ui)
                            .id_salt("sim_eco_run_tbl")
                            .auto_shrink([false, false])
                            .striped(true)
                            .resizable(true)
                            .min_scrolled_height(165.0)
                            .max_scroll_height(165.0)
                            .column(Column::exact(44.0).clip(true))
                            .column(Column::initial(155.0).at_least(115.0).clip(true))
                            .column(Column::initial(145.0).at_least(115.0).clip(true))
                            .column(Column::initial(64.0).at_least(52.0).clip(true))
                            .column(Column::initial(68.0).at_least(54.0).clip(true))
                            .column(Column::remainder().at_least(115.0).clip(true))
                            .column(Column::exact(96.0).clip(true))
                            .header(46.0, |mut h| {
                                for col in headers {
                                    h.col(|ui| {
                                        render_generic_header_cell(
                                            ui, "sim_eco_r_hdr", col, 0, true,
                                            &mut sort_col, &mut sort_asc, &mut col_filters, lang,
                                            &mut |c_idx| collect_run_suggestions(c_idx, &matches, is_fr),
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
                                        let (_, item) = filtered[row.index()];
                                        let rank = row.index() + 1;
                                        let r = &item.profile;
                                        row.col(|ui| { ui.label(egui::RichText::new(format!("#{rank}")).strong().color(if rank == 1 { ThemeTokens::GOLD_5090 } else { ThemeTokens::TEXT_MUTED })); });
                                        row.col(|ui| {
                                            ui.label(egui::RichText::new(&r.name).strong().color(ThemeTokens::CYAN_EDGE))
                                                .on_hover_text(&r.description);
                                        });
                                        row.col(|ui| {
                                            let col = ThemeTokens::sim_runtime_fit_color(item.fit);
                                            let txt = format!("{} ({})", item.fit.label(is_fr), item.fit_note);
                                            ui.label(egui::RichText::new(&txt).size(10.5).color(col))
                                                .on_hover_text(txt);
                                        });
                                        row.col(|ui| { ui.label(egui::RichText::new(format!("{:.1}", r.rating_score())).strong().color(ThemeTokens::GOLD_5090)); });
                                        row.col(|ui| {
                                            if let Some(tps) = r.measured_avg_tps { ui.label(egui::RichText::new(format!("{tps:.0}")).color(ThemeTokens::SUCCESS)); }
                                            else { ui.label(egui::RichText::new("-").color(ThemeTokens::TEXT_MUTED)); }
                                        });
                                        row.col(|ui| { ui.label(egui::RichText::new(r.backends.join(", ")).size(10.5).color(ThemeTokens::TEXT_SECONDARY)); });
                                        row.col(|ui| {
                                            ui.horizontal(|ui| {
                                                let c_lbl = if copied_name == r.name { "[OK]" } else { "Cmd" };
                                                if ui.small_button(c_lbl).clicked() {
                                                    ui.ctx().copy_text(r.install_cmd.clone());
                                                    copied_name = r.name.clone();
                                                }
                                                if ui.small_button("Web").clicked() { let _ = open::that(&r.official_url); }
                                            });
                                        });
                                    });
                                }
                            });
                    });
            });
        });

    ui.ctx().memory_mut(|m| {
        m.data.insert_temp(sort_id, sort_col);
        m.data.insert_temp(asc_id, sort_asc);
        m.data.insert_temp(filt_id, col_filters);
        m.data.insert_temp(copied_id, copied_name);
    });
}

fn sort_runtime_matches(rows: &mut [SimRuntimeMatch], col: usize, asc: bool, is_fr: bool) {
    if col == 0 && asc { return; }
    rows.sort_by(|a, b| {
        let ord = match col {
            0 => b.sim_score.total_cmp(&a.sim_score),
            1 => {
                let c = a.profile.name.to_lowercase().cmp(&b.profile.name.to_lowercase());
                if asc { c } else { c.reverse() }
            }
            2 => {
                let c = a.fit.label(is_fr).cmp(b.fit.label(is_fr));
                if asc { c } else { c.reverse() }
            }
            3 => if asc { a.profile.rating_score().total_cmp(&b.profile.rating_score()) } else { b.profile.rating_score().total_cmp(&a.profile.rating_score()) },
            4 => match (a.profile.measured_avg_tps, b.profile.measured_avg_tps) {
                (Some(x), Some(y)) => if asc { x.total_cmp(&y) } else { y.total_cmp(&x) },
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            },
            5 => {
                let c = a.profile.backends.join(",").cmp(&b.profile.backends.join(","));
                if asc { c } else { c.reverse() }
            }
            _ => b.sim_score.total_cmp(&a.sim_score),
        };
        ord.then_with(|| a.profile.name.to_lowercase().cmp(&b.profile.name.to_lowercase()))
    });
}

fn collect_run_suggestions(col: usize, rows: &[SimRuntimeMatch], is_fr: bool) -> Vec<String> {
    match col {
        0 => (1..=rows.len().min(200)).map(|i| format!("#{i}")).collect(),
        1 => rows.iter().map(|m| m.profile.name.clone()).collect(),
        2 => rows.iter().map(|m| m.fit.label(is_fr).to_string()).collect(),
        5 => rows.iter().flat_map(|m| m.profile.backends.iter().cloned()).collect(),
        _ => rows.iter().enumerate().map(|(i, m)| extract_run_col(col, m, i + 1, is_fr)).collect(),
    }
}

fn extract_run_col(col: usize, m: &SimRuntimeMatch, rank: usize, is_fr: bool) -> String {
    match col {
        0 => format!("#{rank}"),
        1 => format!("{} {} {}", m.profile.name, m.profile.category, m.profile.description),
        2 => format!("{} {}", m.fit.label(is_fr), m.fit_note),
        3 => format!("{:.1}", m.profile.rating_score()),
        4 => m.profile.measured_avg_tps.map_or_else(|| "-".into(), |v| format!("{v:.1}")),
        5 => m.profile.backends.join(", "),
        _ => String::new(),
    }
}
