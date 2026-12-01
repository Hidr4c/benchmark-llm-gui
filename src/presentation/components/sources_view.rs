use eframe::egui;
use crate::domain::model::ModelBenchmark;
use crate::domain::source_leaderboard::{
    build_fallback_pillar_leaderboards, find_matching_leaderboard_idx, SourceLeaderboardsData,
};
use crate::domain::sources::{BenchmarkSourceInfo, SourceCategory};
use crate::presentation::components::sources_leaderboard_panel::render_sources_leaderboard_panel;
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

pub fn render_sources_view(
    ui: &mut egui::Ui,
    all_models: &[ModelBenchmark],
    source_boards: &SourceLeaderboardsData,
    selected_model_id: &mut Option<String>,
    lang: Language,
) {
    let t = lang.t();
    let eco = lang.eco();
    let all = BenchmarkSourceInfo::all_sources();

    let subtab_id = egui::Id::new("sources_active_subtab");
    let board_sel_id = egui::Id::new("sources_selected_board_id");
    let mut subtab: usize = ui.ctx().memory_mut(|m| m.data.get_temp(subtab_id)).unwrap_or(0);
    let mut selected_board_id: Option<String> = ui.ctx().memory_mut(|m| m.data.get_temp(board_sel_id));

    let board_count = if source_boards.leaderboards.is_empty() {
        build_fallback_pillar_leaderboards(all_models).len()
    } else {
        source_boards.leaderboards.len()
    };

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.heading(egui::RichText::new(t.sources_title).color(ThemeTokens::TEXT_PRIMARY).strong());
        ui.add_space(16.0);
        if ui.selectable_label(subtab == 0, format!("{} ({})", eco.src_tab_catalog, all.len())).clicked() {
            subtab = 0;
        }
        if ui.selectable_label(subtab == 1, format!("{} ({board_count})", eco.src_tab_boards)).clicked() {
            subtab = 1;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(format!("{} {}", all.len(), t.sources_count_suffix)).color(ThemeTokens::CYAN_EDGE).strong());
        });
    });

    ui.label(egui::RichText::new(t.sources_subtitle).color(ThemeTokens::TEXT_SECONDARY));
    ui.separator();

    if subtab == 1 {
        render_sources_leaderboard_panel(
            ui,
            all_models,
            source_boards,
            selected_model_id,
            &mut selected_board_id,
            lang,
        );
    } else {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let categories = [
                SourceCategory::MultimodalMedia,
                SourceCategory::CodingHarnesses,
                SourceCategory::LocalRuntimes,
                SourceCategory::AcademicGeneral,
                SourceCategory::CodingDevelopment,
                SourceCategory::AgenticTools,
                SourceCategory::RealWorldEconomic,
                SourceCategory::HardwareSpeed,
                SourceCategory::CommunityLibrary,
                SourceCategory::CloudProprietary,
            ];

            for cat in categories {
                let cat_sources: Vec<&BenchmarkSourceInfo> = all.iter().filter(|s| s.category == cat).collect();
                if cat_sources.is_empty() { continue; }

                ui.add_space(8.0);
                ui.label(egui::RichText::new(cat.label()).size(16.0).color(ThemeTokens::PRIMARY).strong());
                ui.separator();

                for s in cat_sources {
                    egui::Frame::group(ui.style())
                        .fill(ThemeTokens::BG_CARD)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(s.name).size(14.0).strong().color(ThemeTokens::TEXT_PRIMARY));

                                if s.is_connected_live {
                                    ui.label(egui::RichText::new(t.sources_live_badge).color(ThemeTokens::SUCCESS).size(11.0));
                                } else {
                                    ui.label(egui::RichText::new(t.sources_doc_badge).color(ThemeTokens::TEXT_MUTED).size(11.0));
                                }

                                if let Some(idx) = find_matching_leaderboard_idx(&source_boards.leaderboards, s.name, s.url) {
                                    let b = &source_boards.leaderboards[idx];
                                    let btn_lbl = format!("{} ({})", eco.src_btn_view_board, b.entries.len());
                                    if ui.button(egui::RichText::new(btn_lbl).color(ThemeTokens::CYAN_EDGE).strong()).clicked() {
                                        selected_board_id = Some(b.source_id.clone());
                                        subtab = 1;
                                    }
                                }

                                if ui.button(t.view_online).on_hover_text(s.url).clicked() {
                                    let _ = open::that(s.url);
                                }
                            });

                            ui.add_space(3.0);
                            ui.add(egui::Label::new(egui::RichText::new(s.description).color(ThemeTokens::TEXT_SECONDARY)).wrap());

                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(t.sources_metrics_label).color(ThemeTokens::TEXT_MUTED).size(12.0).strong());
                                ui.label(egui::RichText::new(s.metrics_measured).color(ThemeTokens::CYAN_EDGE).size(12.0));
                            });
                        });
                    ui.add_space(4.0);
                }
            }
            ui.add_space(20.0);
        });
    }

    ui.ctx().memory_mut(|m| {
        m.data.insert_temp(subtab_id, subtab);
        if let Some(sid) = selected_board_id {
            m.data.insert_temp(board_sel_id, sid);
        }
    });
}
