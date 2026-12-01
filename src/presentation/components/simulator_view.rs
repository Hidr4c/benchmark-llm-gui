use eframe::egui;
use crate::domain::hardware_detector::DetectedHardware;
use crate::domain::harness::HarnessSnapshotData;
use crate::domain::model::ModelBenchmark;
use crate::domain::runtime::LocalRuntimeProfile;
use crate::domain::simulator::{GpuTier, HardwareRigConfig, RigSimulationResult, SimTargetMode};
use crate::domain::simulator_goal::SimGoal;
use crate::domain::simulator_ranker::{is_model_hardware_compatible, rank_compatible_models, SimTableSort};
use crate::presentation::components::filter_bar::FilterState;
use crate::presentation::components::simulator_config_bar::render_simulator_config_bar;
use crate::presentation::components::simulator_eco_tables::render_simulator_eco_tables;
use crate::presentation::components::simulator_optimizer_panel::render_simulator_optimizer_panel;
use crate::presentation::components::simulator_table_view::render_simulator_compatible_table;
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

pub fn render_simulator_view(
    ui: &mut egui::Ui,
    config: &mut HardwareRigConfig,
    detected_hw: Option<&DetectedHardware>,
    all_models: &[ModelBenchmark],
    harnesses: &HarnessSnapshotData,
    runtimes: &[LocalRuntimeProfile],
    filters: &FilterState,
    selected_model_id: &mut Option<String>,
    is_eco_syncing: bool,
    on_eco_sync: &mut bool,
    lang: Language,
) {
    let t = lang.t();
    let eco = lang.eco();
    let is_fr = lang == Language::French;

    ui.style_mut().spacing.scroll = {
        let mut s = egui::style::ScrollStyle::solid();
        s.bar_width = 10.0;
        s.handle_min_length = 32.0;
        s
    };

    let overflow_key = egui::Id::new("sim_page_has_overflow_below");
    let jump_key = egui::Id::new("sim_page_jump_eco");
    let eco_y_key = egui::Id::new("sim_page_eco_top_y");
    let had_overflow = ui.ctx().memory(|m| m.data.get_temp::<bool>(overflow_key)).unwrap_or(false);
    let jump_eco = ui.ctx().memory_mut(|m| {
        let j = m.data.get_temp::<bool>(jump_key).unwrap_or(false);
        if j { m.data.insert_temp(jump_key, false); }
        j
    });
    let eco_top_y = ui.ctx().memory(|m| m.data.get_temp::<f32>(eco_y_key)).unwrap_or(450.0);
    let cue_h = if had_overflow { 30.0 } else { 0.0 };
    let scroll_max_h = (ui.available_height() - cue_h).max(200.0);
    ui.ctx().memory_mut(|m| m.data.insert_temp(egui::Id::new("sim_viewport_h"), scroll_max_h));

    let mut scroll_area = egui::ScrollArea::vertical()
        .id_salt("sim_page_vscroll")
        .max_height(scroll_max_h)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
    if jump_eco {
        scroll_area = scroll_area.vertical_scroll_offset(eco_top_y.max(0.0));
    }

    let scroll_out = scroll_area.show(ui, |ui| {
        ui.vertical(|ui| {
            let content_top = ui.cursor().top();
            let sim_hdr_rect = ui.available_rect_before_wrap();
            ui.ctx().memory_mut(|m| {
                let area = egui::Rect::from_min_size(sim_hdr_rect.min, egui::vec2(sim_hdr_rect.width(), 46.0));
                m.data.insert_temp(egui::Id::new("tour_target_sim_area"), area);
            });

        ui.horizontal_wrapped(|ui| {
            ui.heading(egui::RichText::new(t.sim_title).strong().color(ThemeTokens::TEXT_PRIMARY));
            if let Some(hw) = detected_hw {
                ui.separator();
                let btn = egui::Button::new(egui::RichText::new(t.sim_load_detected).strong().color(ThemeTokens::CYAN_EDGE));
                if ui.add(btn).on_hover_text(format!("{} :\n{}", if is_fr { "Configuration détectée" } else { "Detected hardware" }, hw.summary())).clicked() {
                    apply_detected_to_config(config, hw);
                }
            }
        });
        ui.label(egui::RichText::new(t.sim_subtitle).color(ThemeTokens::TEXT_MUTED).size(12.0));
        ui.add_space(6.0);

        let pre_sim = config.simulate();
        let compat_count = all_models.iter()
            .filter(|m| is_model_hardware_compatible(m, config, &pre_sim))
            .count();

        render_simulator_config_bar(ui, config, compat_count, t, lang);
        let sim = config.simulate();

        let goal_key = egui::Id::new("sim_active_goal_v1");
        let mut goal = ui.ctx().memory_mut(|m| m.data.get_temp::<SimGoal>(goal_key)).unwrap_or_default();
        let prev_goal = goal;

        ui.add_space(6.0);
        render_kpi_strip(ui, &sim, is_fr);
        ui.add_space(6.0);
        render_goal_selector_bar(ui, &mut goal, is_fr);
        if goal != prev_goal {
            let sort_col = goal.default_sort_col();
            ui.ctx().memory_mut(|m| {
                m.data.insert_temp(goal_key, goal);
                m.data.insert_temp(egui::Id::new("sim_inline_sort_col"), sort_col);
                m.data.insert_temp(egui::Id::new("sim_inline_sort_asc"), false);
            });
            let keep = selected_model_id.as_ref().and_then(|id| all_models.iter().find(|m| &m.id == id))
                .is_some_and(|m| is_model_hardware_compatible(m, config, &sim) && goal.matches_model(m));
            if !keep {
                let mut candidates: Vec<&ModelBenchmark> = all_models.iter()
                    .filter(|m| is_model_hardware_compatible(m, config, &sim))
                    .filter(|m| goal.matches_model(m))
                    .collect();
                candidates.sort_by(|a, b| goal.score_model(b, &filters.sources).total_cmp(&goal.score_model(a, &filters.sources)));
                *selected_model_id = candidates.first().map(|m| m.id.clone());
            }
        }

        ui.add_space(6.0);
        render_simulator_compatible_table(ui, config, &sim, all_models, &filters.sources, selected_model_id, lang);

        let active_model = selected_model_id.as_ref()
            .and_then(|id| all_models.iter().find(|m| &m.id == id))
            .filter(|m| is_model_hardware_compatible(m, config, &sim) && goal.matches_model(m))
            .or_else(|| {
                let mut candidates: Vec<&ModelBenchmark> = all_models.iter()
                    .filter(|m| is_model_hardware_compatible(m, config, &sim))
                    .filter(|m| goal.matches_model(m))
                    .collect();
                candidates.sort_by(|a, b| goal.score_model(b, &filters.sources).total_cmp(&goal.score_model(a, &filters.sources)));
                candidates.first().copied().or_else(|| {
                    let top = rank_compatible_models(all_models, config, &sim, &filters.sources, SimTableSort::Score, true);
                    top.first().and_then(|e| all_models.iter().find(|m| m.id == e.id))
                })
            });

        // Clear/replace stale selection automatically when sliders exclude the previous model
        if selected_model_id.as_ref().and_then(|id| all_models.iter().find(|m| &m.id == id))
            .is_some_and(|m| !is_model_hardware_compatible(m, config, &sim))
        {
            *selected_model_id = active_model.map(|m| m.id.clone());
        }

        let mut opt_sel = selected_model_id.clone().or_else(|| active_model.map(|m| m.id.clone()));
        let opt_before = opt_sel.clone();
        render_simulator_optimizer_panel(ui, config, &sim, all_models, &filters.sources, &mut opt_sel, lang);
        if opt_sel != opt_before {
            *selected_model_id = opt_sel;
        }
        let eco_model = selected_model_id.as_ref()
            .and_then(|id| all_models.iter().find(|m| &m.id == id))
            .or(active_model);
        ui.add_space(6.0);
        let used_above = (ui.cursor().top() - content_top).max(0.0);
        let remaining_h = (scroll_max_h - used_above - 8.0).max(0.0);
        ui.ctx().memory_mut(|m| {
            m.data.insert_temp(eco_y_key, used_above);
            m.data.insert_temp(egui::Id::new("sim_eco_remaining_h"), remaining_h);
        });
        render_simulator_eco_tables(ui, config, eco_model, harnesses, runtimes, is_eco_syncing, on_eco_sync, lang);
        });
    });

    let overflow_below = scroll_out.content_size.y - (scroll_out.state.offset.y + scroll_out.inner_rect.height());
    let show_cue = overflow_below > 18.0;
    ui.ctx().memory_mut(|m| m.data.insert_temp(overflow_key, show_cue));
    if show_cue != had_overflow {
        ui.ctx().request_repaint();
    }
    if had_overflow && show_cue {
        ui.add_space(4.0);
        let cue_btn = egui::Button::new(
            egui::RichText::new(eco.sim_scroll_more_below)
                .strong()
                .size(11.5)
                .color(ThemeTokens::CYAN_EDGE),
        )
        .fill(ThemeTokens::BG_PANEL)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::CYAN_EDGE))
        .min_size(egui::vec2(ui.available_width(), 24.0));
        if ui.add(cue_btn).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            ui.ctx().memory_mut(|m| m.data.insert_temp(jump_key, true));
            ui.ctx().request_repaint();
        }
    }
}

fn apply_detected_to_config(config: &mut HardwareRigConfig, hw: &DetectedHardware) {
    config.platform = hw.matched_platform;
    config.gpu = GpuTier::from_platform(hw.matched_platform);
    config.vram_gb = hw.gpu_vram_gb.unwrap_or_else(|| {
        if hw.matched_platform.is_embedded() && !matches!(hw.matched_platform, crate::domain::hardware::HardwarePlatform::MiniPcCpu) {
            config.gpu.vram_gb()
        } else {
            0.0
        }
    }).clamp(0.0, 1024.0);
    config.ram_gb = hw.total_ram_gb.clamp(0.0, 2048.0);
    config.mode = if matches!(hw.matched_platform, crate::domain::hardware::HardwarePlatform::MiniPcCpu) {
        SimTargetMode::HomeServerNas
    } else {
        SimTargetMode::WorkstationPc
    };
}

fn render_kpi_strip(ui: &mut egui::Ui, sim: &RigSimulationResult, is_fr: bool) {
    let unit = if is_fr { "Go" } else { "GB" };
    let speed_color = if sim.projected_speed_tps >= 35.0 { ThemeTokens::SUCCESS } else if sim.projected_speed_tps >= 15.0 { ThemeTokens::GOLD_5090 } else { ThemeTokens::DANGER };
    let speed_lvl = if is_fr { if sim.projected_speed_tps >= 50.0 { "Très Fluide" } else if sim.projected_speed_tps >= 20.0 { "Interactif" } else { "Lent (Offload)" } } else { if sim.projected_speed_tps >= 50.0 { "Very Fast" } else if sim.projected_speed_tps >= 20.0 { "Interactive" } else { "Slow (Offload)" } };
    let oom_color = if sim.stability_percent >= 80.0 { ThemeTokens::SUCCESS } else if sim.stability_percent >= 50.0 { ThemeTokens::GOLD_5090 } else { ThemeTokens::DANGER };
    let oom_lbl = if is_fr { if sim.stability_percent >= 80.0 { "Stable & Fluide" } else if sim.stability_percent >= 50.0 { "Marge Restreinte" } else { "Risque OOM !" } } else { if sim.stability_percent >= 80.0 { "Stable & Smooth" } else if sim.stability_percent >= 50.0 { "Tight Margin" } else { "OOM Risk!" } };

    let cards = [
        (if is_fr { "[VRAM] MEMOIRE ALLOUEE" } else { "[VRAM] ALLOCATED MEMORY" }, format!("{:.1} {unit}", sim.usable_vram_gb), format!("RAM: {:.1} {unit} | Total IA: {:.1} {unit}", sim.usable_ram_gb, sim.total_ai_capacity_gb), ThemeTokens::TEXT_PRIMARY),
        (if is_fr { "[~] DEBIT INFERENCE" } else { "[~] INFERENCE SPEED" }, format!("{:.0} tok/s", sim.projected_speed_tps), format!("{speed_lvl} | {:.0} {unit}/s", sim.effective_bandwidth_gbps), speed_color),
        (if is_fr { "STABILITE / RISQUE OOM" } else { "STABILITY / OOM RISK" }, format!("{:.0}%", sim.stability_percent), format!("{oom_lbl} ({:.1} {unit})", sim.ram_headroom_gb.max(0.0)), oom_color),
        (if is_fr { "ECONOMIE VS CLOUD" } else { "SAVINGS VS CLOUD" }, format!("-{:.1}%", sim.savings_percent), if is_fr { format!("{:.3} € vs {:.2} € Cloud", sim.cost_per_100_tasks_local_eur, sim.cost_per_100_tasks_cloud_eur) } else { format!("${:.3} vs ${:.2} Cloud", sim.cost_per_100_tasks_local_eur, sim.cost_per_100_tasks_cloud_eur) }, ThemeTokens::SUCCESS),
    ];

    let cols = if ui.available_width() < 960.0 { 2 } else { 4 };
    for chunk in cards.chunks(cols) {
        ui.columns(chunk.len(), |ui_cols| {
            for (i, (title, val, sub, color)) in chunk.iter().enumerate() {
                egui::Frame::group(ui_cols[i].style()).fill(ThemeTokens::BG_CARD).stroke(egui::Stroke::new(1.0, ThemeTokens::TEXT_MUTED)).inner_margin(10.0).show(&mut ui_cols[i], |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(egui::RichText::new(*title).size(10.5).color(ThemeTokens::TEXT_MUTED).strong());
                    ui.label(egui::RichText::new(val).size(20.0).strong().color(*color));
                    ui.label(egui::RichText::new(sub).size(11.0).color(ThemeTokens::TEXT_SECONDARY));
                });
            }
        });
        ui.add_space(4.0);
    }
}

fn render_goal_selector_bar(ui: &mut egui::Ui, goal: &mut SimGoal, is_fr: bool) {
    let label = if is_fr {
        "Domaine IA (Modèles, Config, Harnais & Moteurs) :"
    } else {
        "AI Domain (Models, Config, Harnesses & Engines):"
    };
    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_PANEL)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::BORDER_MUTED))
        .inner_margin(egui::Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width() - 20.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(label).strong().size(12.0).color(ThemeTokens::GOLD_5090));
                for g in SimGoal::all() {
                    let active = *goal == g;
                    let accent = g
                        .badge_rgb()
                        .map(|(r, g, b)| egui::Color32::from_rgb(r, g, b))
                        .unwrap_or(ThemeTokens::CYAN_EDGE);
                    let txt = egui::RichText::new(g.chip_label(is_fr))
                        .size(11.3)
                        .strong()
                        .color(if active { ThemeTokens::TEXT_PRIMARY } else { accent });
                    let mut chip_resp = ui.selectable_label(active, txt);
                    if let Some(sp) = g.specialty() {
                        chip_resp = chip_resp.on_hover_text(sp.description(is_fr));
                    }
                    if chip_resp.clicked() {
                        *goal = g;
                    }
                }
                ui.label(egui::RichText::new(goal.ranking_criterion_label(is_fr)).size(11.0).color(ThemeTokens::TEXT_SECONDARY));
            });
        });
}
