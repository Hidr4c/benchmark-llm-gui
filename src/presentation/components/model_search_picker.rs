use eframe::egui;
use crate::domain::comparator::ModelHardwareMetrics;
use crate::domain::modality::ModelModality;
use crate::domain::model::{ModelBenchmark, SourceSelection};
use crate::domain::simulator::HardwareRigConfig;
use crate::presentation::components::comparator_verdict::render_model_hardware_specs_grid;
use crate::presentation::i18n::{localized_modality_name, Language};
use crate::presentation::theme::ThemeTokens;

pub fn render_graph_search_picker(
    ui: &mut egui::Ui,
    search_query: &mut String,
    all_models: &[ModelBenchmark],
    selected_model_id: &mut Option<String>,
    lang: Language,
) {
    let t_hint = if lang == Language::French {
        "Rechercher un modèle sur le graphe (nom, taille)..."
    } else {
        "Search a model on plot (name, size)..."
    };

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(if lang == Language::French { "Recherche :" } else { "Search:" }).strong().size(12.0));
        ui.add(
            egui::TextEdit::singleline(search_query)
                .id_source("graph_search_model_input")
                .desired_width(340.0),
        ).on_hover_text(t_hint);
        if !search_query.is_empty() && ui.small_button(if lang == Language::French { "Effacer" } else { "Clear" }).clicked() {
            search_query.clear();
        }
    });

    if search_query.trim().len() >= 2 {
        let q = search_query.trim().to_lowercase();
        let matches: Vec<&ModelBenchmark> = all_models
            .iter()
            .filter(|m| m.name.to_lowercase().contains(&q) || m.family.to_lowercase().contains(&q) || m.id.to_lowercase().contains(&q))
            .take(50)
            .collect();

        if !matches.is_empty() {
            egui::Frame::group(ui.style())
                .fill(ThemeTokens::BG_CARD)
                .stroke(egui::Stroke::new(1.0, ThemeTokens::CYAN_EDGE))
                .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(format!("Résultats ({}) - Cliquez pour localiser :", matches.len()))
                            .size(11.0)
                            .color(ThemeTokens::TEXT_MUTED),
                    );
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        for m in matches {
                            ui.horizontal(|ui| {
                                let is_sel = selected_model_id.as_deref() == Some(&m.id);
                                let mod_col = ThemeTokens::modality_color(m.modality);
                                ui.label(egui::RichText::new(format!("[{}]", m.modality.tag_short())).strong().size(10.0).color(mod_col));
                                let score_str = format!("{:.1} pts", m.score_for_sources(&SourceSelection::default()).unwrap_or(0.0));
                                let size_str = if m.is_cloud { "Cloud API".into() } else { format!("{:.1} Go", m.size_gb) };
                                let col = if is_sel { ThemeTokens::GOLD_5090 } else { ThemeTokens::TEXT_PRIMARY };
                                ui.label(egui::RichText::new(&m.name).strong().size(11.5).color(col));
                                ui.label(egui::RichText::new(format!("({}, {})", size_str, score_str)).size(11.0).color(ThemeTokens::TEXT_MUTED));
                                if ui.button(egui::RichText::new("Localiser").strong().color(ThemeTokens::CYAN_EDGE)).clicked() {
                                    *selected_model_id = Some(m.id.clone());
                                }
                            });
                        }
                    });
                });
        }
    }
}

pub fn comp_browse_id(slot_num: usize) -> egui::Id {
    egui::Id::new(format!("comp_slot_browse_{slot_num}"))
}

pub fn render_slot_model_card(
    ui: &mut egui::Ui,
    slot_num: usize,
    slot_id: &mut Option<String>,
    query: &mut String,
    type_filter: &mut Option<ModelModality>,
    other_modality: Option<ModelModality>,
    all_models: &[ModelBenchmark],
    metrics: Option<&ModelHardwareMetrics>,
    rig: &HardwareRigConfig,
    color: egui::Color32,
    lang: Language,
) {
    let cg = lang.comp_guide();
    let current_model = slot_id.as_ref().and_then(|id| all_models.iter().find(|m| &m.id == id));
    let mut browse_open = ui.ctx().memory_mut(|m| m.data.get_temp::<bool>(comp_browse_id(slot_num))).unwrap_or(false);

    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_CARD)
        .stroke(egui::Stroke::new(1.5, color))
        .inner_margin(egui::Margin::symmetric(10.0, 7.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let slot_title = if lang == Language::French { format!("[Modèle #{}]", slot_num) } else { format!("[Model #{}]", slot_num) };
                ui.label(egui::RichText::new(slot_title).color(color).strong().size(13.0));
                if let Some(m) = current_model {
                    let mod_col = ThemeTokens::modality_color(m.modality);
                    egui::Frame::none()
                        .fill(mod_col.linear_multiply(0.18))
                        .stroke(egui::Stroke::new(1.0, mod_col))
                        .rounding(4.0)
                        .inner_margin(egui::Margin::symmetric(5.0, 1.0))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(format!("[{}] {}", m.modality.tag_short(), localized_modality_name(m.modality, lang))).strong().size(10.5).color(mod_col));
                        });
                    ui.label(egui::RichText::new(&m.name).strong().size(12.5).color(ThemeTokens::TEXT_PRIMARY));
                } else {
                    let no_model_text = if lang == Language::French { "Aucun modèle sélectionné" } else { "No model selected" };
                    ui.label(egui::RichText::new(no_model_text).italics().size(12.0).color(ThemeTokens::TEXT_MUTED));
                }

                let clear_btn = if lang == Language::French { "Effacer" } else { "Clear" };
                if current_model.is_some() && ui.small_button(clear_btn).clicked() {
                    *slot_id = None;
                    query.clear();
                }
            });

            ui.add_space(3.0);

            // Search input field + browse button
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(if lang == Language::French { "Recherche :" } else { "Search:" }).size(11.0).color(ThemeTokens::TEXT_MUTED));
                let slot_hint = if lang == Language::French { "Saisir nom, famille ou taille..." } else { "Type name, family or size..." };
                ui.add(
                    egui::TextEdit::singleline(query)
                        .id_source(egui::Id::new("comparator_slot_search").with(slot_num))
                        .desired_width(195.0),
                ).on_hover_text(slot_hint);
                if !query.is_empty() && ui.small_button("X").clicked() {
                    query.clear();
                }
                let browse_lbl = if browse_open { format!("{} [-]", cg.browse_type_btn) } else { format!("{} [+]", cg.browse_type_btn) };
                if ui.small_button(egui::RichText::new(browse_lbl).color(ThemeTokens::CYAN_EDGE).size(10.5)).clicked() {
                    browse_open = !browse_open;
                    ui.ctx().memory_mut(|m| m.data.insert_temp(comp_browse_id(slot_num), browse_open));
                }
                if let Some(other) = other_modality {
                    if *type_filter != Some(other) {
                        let same_lbl = format!("{} {}", cg.filter_same_type_prefix, other.tag_short());
                        if ui.small_button(egui::RichText::new(same_lbl).color(ThemeTokens::modality_color(other)).size(10.5)).clicked() {
                            *type_filter = Some(other);
                            browse_open = true;
                            ui.ctx().memory_mut(|m| m.data.insert_temp(comp_browse_id(slot_num), true));
                        }
                    }
                }
            });

            // Quick modality filter pills
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(cg.type_label).size(10.5).color(ThemeTokens::TEXT_MUTED));
                if ui.selectable_label(type_filter.is_none(), egui::RichText::new(cg.filter_all_types).size(10.0)).clicked() {
                    *type_filter = None;
                }
                for m_type in ModelModality::all() {
                    let active = *type_filter == Some(m_type);
                    let col = ThemeTokens::modality_color(m_type);
                    if ui.selectable_label(active, egui::RichText::new(m_type.tag_short()).size(10.0).color(if active { ThemeTokens::TEXT_PRIMARY } else { col })).clicked() {
                        *type_filter = Some(m_type);
                        browse_open = true;
                        ui.ctx().memory_mut(|m| m.data.insert_temp(comp_browse_id(slot_num), true));
                    }
                }
            });

            // Autocomplete or browse suggestions popup
            let show_list = browse_open || query.trim().len() >= 2;
            if show_list {
                let q = query.trim().to_lowercase();
                let mut matches: Vec<&ModelBenchmark> = all_models
                    .iter()
                    .filter(|m| type_filter.is_none_or(|tf| m.modality == tf))
                    .filter(|m| {
                        q.len() < 2
                            || m.name.to_lowercase().contains(&q)
                            || m.family.to_lowercase().contains(&q)
                            || m.id.to_lowercase().contains(&q)
                    })
                    .collect();
                matches.sort_by(|a, b| {
                    let sa = a.score_for_sources(&SourceSelection::default()).unwrap_or(0.0);
                    let sb = b.score_for_sources(&SourceSelection::default()).unwrap_or(0.0);
                    sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
                });
                matches.truncate(45);

                if !matches.is_empty() {
                    egui::Frame::group(ui.style())
                        .fill(ThemeTokens::BG_PANEL)
                        .stroke(egui::Stroke::new(1.0, color))
                        .inner_margin(egui::Margin::symmetric(6.0, 3.0))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("Cliquez pour choisir ({}) :", matches.len())).size(10.5).color(ThemeTokens::TEXT_MUTED));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if browse_open && ui.small_button("X").clicked() {
                                        ui.ctx().memory_mut(|m| m.data.insert_temp(comp_browse_id(slot_num), false));
                                    }
                                });
                            });
                            egui::ScrollArea::vertical().id_salt(format!("comp_pick_scroll_{slot_num}")).max_height(170.0).show(ui, |ui| {
                                for m in matches {
                                    ui.horizontal(|ui| {
                                        let m_col = ThemeTokens::modality_color(m.modality);
                                        ui.label(egui::RichText::new(format!("[{}]", m.modality.tag_short())).strong().size(10.0).color(m_col));
                                        let score_str = format!("{:.1} pts", m.score_for_sources(&SourceSelection::default()).unwrap_or(0.0));
                                        let size_str = if m.is_cloud { "Cloud API".into() } else { format!("{:.1} Go", m.size_gb) };
                                        if ui.button(egui::RichText::new(&m.name).strong().size(11.0).color(color)).clicked() {
                                            *slot_id = Some(m.id.clone());
                                            query.clear();
                                            ui.ctx().memory_mut(|m| m.data.insert_temp(comp_browse_id(slot_num), false));
                                        }
                                        ui.label(egui::RichText::new(format!("({}, {})", size_str, score_str)).size(10.5).color(ThemeTokens::TEXT_MUTED));
                                    });
                                }
                            });
                        });
                }
            }

            // Specs metadata badge of selected model
            if let Some(m) = current_model {
                ui.add_space(3.0);
                let size_text = if m.is_cloud { "Cloud API".into() } else { format!("{:.1} Go", m.size_gb) };
                let score = m.score_for_sources(&SourceSelection::default()).unwrap_or(0.0);
                let year = m.release_year_label();
                let mod_name = localized_modality_name(m.modality, lang);
                let text = if lang == Language::French {
                    format!("Type : {}  |  Empreinte : {}  |  Année : {}  |  Score : {:.1} pts", mod_name, size_text, year, score)
                } else {
                    format!("Type: {}  |  Footprint: {}  |  Year: {}  |  Score: {:.1} pts", mod_name, size_text, year, score)
                };
                ui.add(egui::Label::new(egui::RichText::new(text).size(10.5).color(ThemeTokens::TEXT_SECONDARY)).wrap());

                if let Some(met) = metrics {
                    ui.add_space(3.0);
                    render_model_hardware_specs_grid(ui, met, rig, color, lang);
                }
            }
        });
}
