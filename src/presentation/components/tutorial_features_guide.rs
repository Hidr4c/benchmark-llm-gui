use eframe::egui;
use crate::presentation::components::top_bar::AppTab;
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

struct FeatureTabCard<'a> {
    title: &'a str,
    desc: &'a str,
    btn: &'a str,
    accent: egui::Color32,
    target: AppTab,
}

/// Renders the responsive overview of all 8 application tabs and v1.2+ interactive features.
pub fn render_app_map_and_new_features_guide(
    ui: &mut egui::Ui,
    active_tab: &mut AppTab,
    lang: Language,
) {
    let cg = lang.comp_guide();
    let avail_w = ui.available_width();

    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_PANEL)
        .stroke(egui::Stroke::new(1.2, ThemeTokens::CYAN_EDGE))
        .inner_margin(12.0)
        .rounding(8.0)
        .show(ui, |ui| {
            ui.set_width((avail_w - 24.0).max(160.0));
            ui.add(egui::Label::new(egui::RichText::new(cg.app_map_title).size(14.5).color(ThemeTokens::CYAN_EDGE).strong()).wrap());
            ui.add_space(2.0);
            ui.add(egui::Label::new(egui::RichText::new(cg.app_map_desc).color(ThemeTokens::TEXT_MUTED).size(11.5)).wrap());
            ui.add_space(8.0);

            let cards = [
                FeatureTabCard { title: cg.tab_sim_title, desc: cg.tab_sim_desc, btn: cg.tab_sim_btn, accent: ThemeTokens::CYAN_EDGE, target: AppTab::Simulator },
                FeatureTabCard { title: cg.tab_models_title, desc: cg.tab_models_desc, btn: cg.tab_models_btn, accent: ThemeTokens::GOLD_5090, target: AppTab::Table },
                FeatureTabCard { title: cg.tab_pareto_title, desc: cg.tab_pareto_desc, btn: cg.tab_pareto_btn, accent: ThemeTokens::PRIMARY, target: AppTab::Graph },
                FeatureTabCard { title: cg.tab_comp_title, desc: cg.tab_comp_desc, btn: cg.tab_comp_btn, accent: ThemeTokens::WARNING, target: AppTab::Comparator },
                FeatureTabCard { title: cg.tab_harn_title, desc: cg.tab_harn_desc, btn: cg.tab_harn_btn, accent: ThemeTokens::PURPLE_ACCENT, target: AppTab::Harnesses },
                FeatureTabCard { title: cg.tab_run_title, desc: cg.tab_run_desc, btn: cg.tab_run_btn, accent: ThemeTokens::SUCCESS, target: AppTab::Runtimes },
            ];

            if avail_w < 840.0 {
                for card in &cards {
                    render_feature_card(ui, card, active_tab);
                    ui.add_space(8.0);
                }
            } else {
                for pair in cards.chunks(2) {
                    ui.columns(2, |cols| {
                        render_feature_card(&mut cols[0], &pair[0], active_tab);
                        if let Some(second) = pair.get(1) {
                            render_feature_card(&mut cols[1], second, active_tab);
                        }
                    });
                    ui.add_space(8.0);
                }
            }

            let src_card = FeatureTabCard {
                title: cg.tab_src_title,
                desc: cg.tab_src_desc,
                btn: cg.tab_src_btn,
                accent: ThemeTokens::TEXT_PRIMARY,
                target: AppTab::Sources,
            };
            render_feature_card(ui, &src_card, active_tab);
        });
}

fn render_feature_card(ui: &mut egui::Ui, card: &FeatureTabCard<'_>, active_tab: &mut AppTab) {
    let w = (ui.available_width() - 2.0).max(140.0);
    ui.push_id(card.title, |ui| {
        egui::Frame::group(ui.style())
            .fill(ThemeTokens::BG_CARD)
            .stroke(egui::Stroke::new(1.0, ThemeTokens::BORDER_MUTED))
            .inner_margin(10.0)
            .rounding(6.0)
            .show(ui, |ui| {
                ui.set_width((w - 20.0).max(120.0));
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(egui::RichText::new(card.title).strong().color(card.accent).size(12.5)).wrap());
                    ui.add_space(4.0);
                    ui.add(egui::Label::new(egui::RichText::new(card.desc).color(ThemeTokens::TEXT_SECONDARY).size(11.3)).wrap());
                    ui.add_space(6.0);
                    if ui.button(egui::RichText::new(card.btn).color(card.accent).strong().size(11.3)).clicked() {
                        *active_tab = card.target;
                    }
                });
            });
    });
}
