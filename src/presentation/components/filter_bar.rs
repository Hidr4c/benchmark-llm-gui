use eframe::egui;
use crate::domain::hardware::HardwarePlatform;
use crate::domain::specialty::DomainSpecialty;
use crate::presentation::components::domain_chip_bar::render_domain_chip_bar;
use crate::presentation::components::filter_bar_advanced::render_advanced_panel;
pub use crate::presentation::filtering::{FilterState, ModalityFilter, ModelScope, SizeCategory, SpecialtyFilter, TableColumnMode, UserPriority};
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

pub fn render_filter_bar(
    ui: &mut egui::Ui,
    filters: &mut FilterState,
    available_families: &[String],
    total_count: usize,
    matching_count: usize,
    on_auto_detect: &mut bool,
    on_export: &mut bool,
    lang: Language,
) {
    let t = lang.t();
    ui.vertical(|ui| {
        // --- Row 1: Central Core Actions (Single Fluid Line) ---
        ui.horizontal_wrapped(|ui| {
            // 1. Choix du type de LLM (Périmètre : Local vs Cloud vs Tous)
            let scope_label = match filters.scope {
                ModelScope::LocalOnly => t.scope_local,
                ModelScope::CloudOnly => t.scope_cloud,
                ModelScope::All => t.scope_all,
            };
            let scope_resp = egui::ComboBox::from_id_salt("scope_combo")
                .selected_text(scope_label)
                .width(135.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(filters.scope == ModelScope::All, t.scope_all).clicked() { filters.scope = ModelScope::All; }
                    if ui.selectable_label(filters.scope == ModelScope::LocalOnly, t.scope_local).clicked() { filters.scope = ModelScope::LocalOnly; }
                    if ui.selectable_label(filters.scope == ModelScope::CloudOnly, t.scope_cloud).clicked() { filters.scope = ModelScope::CloudOnly; }
                }).response;
            ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("tour_target_scope"), scope_resp.rect));
            scope_resp.on_hover_text(t.scope_tooltip);

            ui.separator();

            // 2. Unified AI Domain / Usage selector (LLM/Analysis vs Generation Output — zero Type duplication)
            let is_fr = lang == Language::French;
            let spec_label = match filters.specialty {
                SpecialtyFilter::All => if is_fr { "Tous les domaines" } else { "All Domains" },
                SpecialtyFilter::Specific(s) => if is_fr { s.label_fr() } else { s.label_en() },
            };
            egui::ComboBox::from_id_salt("filter_bar_domain_combo")
                .selected_text(spec_label)
                .width(210.0)
                .show_ui(ui, |ui| {
                    let all_lbl = if is_fr { "Tous les domaines (Vue mixte)" } else { "All Domains (Mixed)" };
                    if ui.selectable_label(filters.specialty == SpecialtyFilter::All, all_lbl).clicked() {
                        filters.specialty = SpecialtyFilter::All;
                        filters.modality = ModalityFilter::All;
                    }
                    for (hdr, specs) in DomainSpecialty::filter_groups(is_fr) {
                        ui.separator();
                        ui.label(egui::RichText::new(hdr).size(10.5).strong().color(ThemeTokens::TEXT_MUTED));
                        for &s in specs {
                            let is_sel = filters.specialty == SpecialtyFilter::Specific(s);
                            let item_lbl = format!("[{}] {}", s.badge_text(), if is_fr { s.label_fr() } else { s.label_en() });
                            if ui.selectable_label(is_sel, item_lbl).on_hover_text(s.description(is_fr)).clicked() {
                                filters.specialty = SpecialtyFilter::Specific(s);
                                filters.modality = ModalityFilter::All;
                            }
                        }
                    }
                }).response.on_hover_text(if is_fr {
                    "Domaine métier clair : sépare les LLM d'analyse (Entrée VLM/OCR/ASR) des générateurs (Sortie Image/Vidéo/3D/TTS/Musique)"
                } else {
                    "Clear domain selector separating input analysis LLMs (VLM/OCR/ASR) from output generators (Image/Video/3D/TTS/Music)"
                });

            if filters.specialty != SpecialtyFilter::All && ui.small_button("X").on_hover_text(if is_fr { "Reinitialiser le domaine" } else { "Reset domain" }).clicked() {
                filters.specialty = SpecialtyFilter::All;
                filters.modality = ModalityFilter::All;
            }

            ui.separator();

            // 3. Choix des Benchmarks (Sources croisées / Dev Agentique / Code / Agents)
            let eco = lang.eco();
            egui::ComboBox::from_id_salt("benchmark_source_combo")
                .selected_text(match () {
                    _ if filters.sources.is_all() => t.bench_avg,
                    _ if filters.sources.is_dev_agentic() => eco.bench_dev_agentic,
                    _ if filters.sources.is_open_llm_only() => t.bench_general,
                    _ if filters.sources.is_coding_only() => t.bench_coding,
                    _ if filters.sources.is_agentic_only() => t.bench_agentic,
                    _ if filters.sources.is_real_world_only() => t.bench_real_world,
                    _ => if lang == Language::French { "Mix Personnalisé" } else { "Custom Blend" },
                })
                .width(175.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(filters.sources.is_all(), t.bench_avg).on_hover_text(eco.bench_tip_all).clicked() {
                        filters.sources.open_llm = true; filters.sources.coding = true; filters.sources.agentic = true; filters.sources.real_world = true;
                    }
                    if ui.selectable_label(filters.sources.is_dev_agentic(), eco.bench_dev_agentic).on_hover_text(eco.bench_tip_dev_agentic).clicked() {
                        filters.sources = crate::domain::model::SourceSelection::dev_agentic();
                    }
                    if ui.selectable_label(filters.sources.is_coding_only(), t.bench_coding).on_hover_text(eco.bench_tip_coding).clicked() {
                        filters.sources.open_llm = false; filters.sources.coding = true; filters.sources.agentic = false; filters.sources.real_world = false;
                    }
                    if ui.selectable_label(filters.sources.is_agentic_only(), t.bench_agentic).on_hover_text(eco.bench_tip_agentic).clicked() {
                        filters.sources.open_llm = false; filters.sources.coding = false; filters.sources.agentic = true; filters.sources.real_world = false;
                    }
                    if ui.selectable_label(filters.sources.is_real_world_only(), t.bench_real_world).on_hover_text(eco.bench_tip_real_world).clicked() {
                        filters.sources.open_llm = false; filters.sources.coding = false; filters.sources.agentic = false; filters.sources.real_world = true;
                    }
                    if ui.selectable_label(filters.sources.is_open_llm_only(), t.bench_general).on_hover_text(eco.bench_tip_general).clicked() {
                        filters.sources.open_llm = true; filters.sources.coding = false; filters.sources.agentic = false; filters.sources.real_world = false;
                    }
                }).response.on_hover_text(t.bench_tooltip);

            ui.separator();

            // 4. Choix des Critères / Tri (Plus Intelligent, Plus Rapide, etc.)
            let priority_lbl = match filters.priority {
                UserPriority::Intelligence => t.priority_intel,
                UserPriority::Efficiency => t.priority_efficiency,
                UserPriority::Speed => t.priority_speed,
                UserPriority::Compactness => t.priority_compact,
                UserPriority::RealWorld => t.priority_real_world,
            };
            egui::ComboBox::from_id_salt("priority_combo")
                .selected_text(priority_lbl)
                .width(145.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_label(filters.priority == UserPriority::Intelligence, t.priority_intel).clicked() { filters.set_priority(UserPriority::Intelligence); }
                    if ui.selectable_label(filters.priority == UserPriority::Speed, t.priority_speed).clicked() { filters.set_priority(UserPriority::Speed); }
                    if ui.selectable_label(filters.priority == UserPriority::Efficiency, t.priority_efficiency).clicked() { filters.set_priority(UserPriority::Efficiency); }
                    if ui.selectable_label(filters.priority == UserPriority::RealWorld, t.priority_real_world).clicked() { filters.set_priority(UserPriority::RealWorld); }
                    if ui.selectable_label(filters.priority == UserPriority::Compactness, t.priority_compact).clicked() { filters.set_priority(UserPriority::Compactness); }
                }).response.on_hover_text(t.priority_tooltip);

            ui.separator();

            // 4. Champ de Recherche de Modèle
            ui.label(egui::RichText::new(if lang == Language::French { "Recherche :" } else { "Search:" }).size(11.5).color(ThemeTokens::TEXT_MUTED));
            ui.add(
                egui::TextEdit::singleline(&mut filters.search_text)
                    .id_source("global_search_model_text")
                    .desired_width(140.0)
            ).on_hover_text(t.search_tooltip);

            if !filters.search_text.is_empty() && ui.button("X").clicked() {
                filters.search_text.clear();
            }

            ui.separator();

            // 5. Choix du Matériel & Détecter le PC
            let hw_label = if filters.hardware == HardwarePlatform::All { t.hw_all } else { filters.hardware.label() };
            let hw_resp = egui::ComboBox::from_id_salt("hardware_combo")
                .selected_text(hw_label)
                .width(155.0)
                .show_ui(ui, |ui| {
                    ui.label(egui::RichText::new("--- Smartphones & Mobiles ---").color(ThemeTokens::TEXT_MUTED).size(10.5));
                    let mobiles = [
                        HardwarePlatform::SmartphoneMid,
                        HardwarePlatform::SmartphoneHigh,
                        HardwarePlatform::SmartphonePro,
                    ];
                    for hw in mobiles {
                        if ui.selectable_label(filters.hardware == hw, hw.label()).clicked() {
                            filters.hardware = hw;
                            if filters.scope == ModelScope::CloudOnly { filters.scope = ModelScope::All; }
                        }
                    }

                    ui.separator();
                    ui.label(egui::RichText::new("--- Cartes Graphiques PC ---").color(ThemeTokens::TEXT_MUTED).size(10.5));
                    let gpus = [
                        HardwarePlatform::All,
                        HardwarePlatform::Gpu8Gb,
                        HardwarePlatform::Gpu12Gb,
                        HardwarePlatform::Gpu16Gb,
                        HardwarePlatform::Gpu24Gb,
                        HardwarePlatform::Gpu32Gb,
                        HardwarePlatform::Workstation,
                    ];
                    for hw in gpus {
                        let lbl = if hw == HardwarePlatform::All { t.hw_all } else { hw.label() };
                        if ui.selectable_label(filters.hardware == hw, lbl).clicked() {
                            filters.hardware = hw;
                            if filters.scope == ModelScope::CloudOnly { filters.scope = ModelScope::All; }
                        }
                    }

                    ui.separator();
                    ui.label(egui::RichText::new("--- Systemes Embarques & IoT ---").color(ThemeTokens::TEXT_MUTED).size(10.5));
                    let edges = [
                        HardwarePlatform::RaspberryPi5,
                        HardwarePlatform::JetsonOrinNano,
                        HardwarePlatform::RaspberryPi4,
                        HardwarePlatform::MiniPcCpu,
                        HardwarePlatform::MicroIoT,
                    ];
                    for hw in edges {
                        if ui.selectable_label(filters.hardware == hw, hw.label()).clicked() {
                            filters.hardware = hw;
                            if filters.scope == ModelScope::CloudOnly { filters.scope = ModelScope::All; }
                        }
                    }
                }).response;
            ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("tour_target_hardware"), hw_resp.rect));
            hw_resp.on_hover_text(t.hw_tooltip);

            let detect_btn = egui::Button::new(
                egui::RichText::new(t.btn_auto_detect)
                    .color(ThemeTokens::CYAN_EDGE)
                    .strong()
            );
            let detect_resp = ui.add(detect_btn).on_hover_text(t.tooltip_auto_detect);
            ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("tour_target_detect"), detect_resp.rect));
            if detect_resp.clicked() {
                *on_auto_detect = true;
                if filters.scope == ModelScope::CloudOnly { filters.scope = ModelScope::All; }
            }

            ui.separator();

            // 6. Bouton Filtres Avancés
            let adv_text = if lang == Language::French {
                if filters.show_advanced { "Masquer Filtres ^" } else { "Filtres Avances v" }
            } else {
                if filters.show_advanced { "Hide Filters ^" } else { "Advanced Filters v" }
            };
            let adv_resp = ui.button(egui::RichText::new(adv_text).color(if filters.show_advanced { ThemeTokens::CYAN_EDGE } else { ThemeTokens::TEXT_PRIMARY }));
            ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("tour_target_adv_filters"), adv_resp.rect));
            if adv_resp.clicked() {
                filters.show_advanced = !filters.show_advanced;
            }

            ui.separator();

            let reset_lbl = if lang == Language::French { "Reinitialiser" } else { "Reset" };
            if ui.button(egui::RichText::new(reset_lbl).color(ThemeTokens::WARNING).strong()).on_hover_text(if lang == Language::French {
                "Reinitialiser tous les filtres, le materiel et les tris"
            } else {
                "Reset all active filters, hardware and sorts"
            }).clicked() {
                filters.reset();
                filters.table_prefs.reset_filters();
            }


            ui.separator();

            // 7. Compteur visible
            let counter_resp = ui.label(
                egui::RichText::new(format!("{matching_count} / {total_count}"))
                    .color(if matching_count > 0 { ThemeTokens::SUCCESS } else { ThemeTokens::WARNING })
                    .strong()
            );
            ui.ctx().memory_mut(|m| {
                m.data.insert_temp(egui::Id::new("tour_result_scope"), counter_resp.rect);
                m.data.insert_temp(egui::Id::new("tour_result_hardware"), counter_resp.rect);
            });


            // 9. Indicateur des filtres de colonnes actifs (intégré en ligne sans saut de layout)
            let active_filters = filters.table_prefs.active_filter_count();
            if active_filters > 0 {
                ui.separator();
                let clear_lbl = format!("Filtres ({active_filters}) x");
                if ui.button(egui::RichText::new(clear_lbl).color(ThemeTokens::CYAN_EDGE).strong().size(11.0))
                    .on_hover_text(t.table_menu.menu_clear_all_filters)
                    .clicked()
                {
                    filters.table_prefs.reset_filters();
                }
            }
        });

        // --- Row 2: Arena-style quick Domain pills + Unified Advanced Filters ---
        render_domain_chip_bar(ui, filters, lang);
        render_advanced_panel(ui, filters, available_families, on_export, lang);
    });
}

/// Returns logically separated domain sections (LLM/Code, Visual/3D, Audio/Voice, Sciences/Engineering).
pub fn domain_filter_groups(is_fr: bool) -> [(&'static str, &'static [DomainSpecialty]); 4] {
    DomainSpecialty::filter_groups(is_fr)
}
