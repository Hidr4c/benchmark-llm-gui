use eframe::egui;
use crate::domain::simulator::HardwareRigConfig;
use crate::presentation::i18n::{Language, Translations};
use crate::presentation::theme::ThemeTokens;

/// Renders the live-reactive Hardware Configuration Bar (`VRAM 0..1024 GB`, `RAM 0..2048 GB`).
pub fn render_simulator_config_bar(
    ui: &mut egui::Ui,
    config: &mut HardwareRigConfig,
    compatible_count: usize,
    t: &Translations,
    lang: Language,
) {
    let is_fr = lang == Language::French;
    let unit = if is_fr { "Go" } else { "GB" };
    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_CARD)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::TEXT_MUTED))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().slider_width = 210.0;
                let vram_lbl = if is_fr { "VRAM (GPU) :" } else { "VRAM (GPU):" };
                ui.label(egui::RichText::new(vram_lbl).strong().color(ThemeTokens::CYAN_EDGE));
                let vram_slider = ui.add(
                    egui::Slider::new(&mut config.vram_gb, 0.0..=1024.0)
                        .logarithmic(true)
                        .smallest_positive(1.0)
                        .step_by(1.0)
                        .max_decimals(0)
                        .suffix(format!(" {unit}")),
                );
                if vram_slider.changed() {
                    config.sync_tier_from_sliders();
                }

                for &preset in &[0.0_f32, 8.0, 12.0, 16.0, 24.0, 32.0, 80.0, 256.0, 512.0, 1024.0] {
                    let lbl = if preset == 0.0 {
                        "CPU".to_string()
                    } else {
                        format!("{preset:.0}")
                    };
                    let active = (config.vram_gb - preset).abs() < 0.05;
                    if ui.selectable_label(active, egui::RichText::new(lbl).size(10.5)).clicked() {
                        config.vram_gb = preset;
                        config.sync_tier_from_sliders();
                    }
                }

                ui.separator();
                ui.label(egui::RichText::new(if is_fr { "Disque Max :" } else { "Max Disk:" }).strong().color(ThemeTokens::TEXT_PRIMARY));
                render_storage_combo(ui, config, is_fr);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let count_lbl = if is_fr {
                        format!("{compatible_count} modèles compatibles")
                    } else {
                        format!("{compatible_count} compatible models")
                    };
                    let count_col = if compatible_count > 0 { ThemeTokens::SUCCESS } else { ThemeTokens::DANGER };
                    ui.label(egui::RichText::new(count_lbl).strong().size(11.5).color(count_col));
                });
            });

            ui.add_space(5.0);
            ui.separator();
            ui.add_space(4.0);
            render_memory_sliders(ui, config, t, unit);
        });
}

fn render_storage_combo(ui: &mut egui::Ui, config: &mut HardwareRigConfig, is_fr: bool) {
    let storage_lbl = match config.max_storage_gb {
        None => if is_fr { "Illimité (Tous)" } else { "Unlimited (All)" },
        Some(s) if s <= 0.6 => "500 Mo (IoT)",
        Some(s) if s <= 1.2 => "1 Go (Mobile)",
        Some(s) if s <= 2.2 => "2 Go (Mobile Pro)",
        Some(s) if s <= 4.2 => "4 Go (Edge / PC)",
        Some(s) if s <= 8.2 => "8 Go (7B-8B)",
        Some(s) if s <= 16.2 => "16 Go (14B-30B)",
        Some(s) if s <= 32.5 => "32 Go (Large)",
        Some(s) if s <= 130.0 => "128 Go (Workstation)",
        Some(_) => "512 Go (Cluster)",
    };
    egui::ComboBox::from_id_salt("sim_storage_dropdown")
        .selected_text(egui::RichText::new(storage_lbl).strong())
        .width(155.0)
        .show_ui(ui, |ui| {
            let unlim = if is_fr { "Illimité (Tous modèles)" } else { "Unlimited (All models)" };
            for (val, lbl) in [
                (None, unlim),
                (Some(0.5), "500 MB (IoT)"),
                (Some(1.0), "1.0 GB (Mobile)"),
                (Some(2.0), "2.0 GB (Mobile Pro)"),
                (Some(4.0), "4.0 GB (Edge / PC)"),
                (Some(8.0), "8.0 GB (7B-8B)"),
                (Some(16.0), "16.0 GB (14B-30B)"),
                (Some(32.0), "32.0 GB (Large)"),
                (Some(128.0), "128.0 GB (Workstation)"),
                (Some(512.0), "512.0 GB (Cluster)"),
            ] {
                if ui.selectable_label(config.max_storage_gb == val, lbl).clicked() {
                    config.max_storage_gb = val;
                }
            }
        });
}

fn render_memory_sliders(ui: &mut egui::Ui, config: &mut HardwareRigConfig, t: &Translations, unit: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().slider_width = 210.0;
        ui.label(egui::RichText::new(t.sim_ram_label).strong());
        let ram_slider = ui.add(
            egui::Slider::new(&mut config.ram_gb, 0.0..=2048.0)
                .logarithmic(true)
                .smallest_positive(1.0)
                .step_by(1.0)
                .max_decimals(0)
                .suffix(format!(" {unit}")),
        );
        if ram_slider.changed() {
            config.ram_gb = config.ram_gb.clamp(0.0, 2048.0);
        }
        for &preset in &[0.0_f32, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 512.0, 1024.0, 2048.0] {
            let active = (config.ram_gb - preset).abs() < 0.05;
            if ui.selectable_label(active, egui::RichText::new(format!("{preset:.0}")).size(10.5)).clicked() {
                config.ram_gb = preset;
            }
        }
        let preview = config.simulate();
        let os_res = (config.ram_gb - preview.usable_ram_gb).max(0.0);
        let status_txt = format!(
            "({:.1} {unit} - {:.1} OS = {:.1} {unit} IA | VRAM {:.1} {unit} util.)",
            config.ram_gb, os_res, preview.usable_ram_gb, preview.usable_vram_gb
        );
        ui.label(egui::RichText::new(status_txt).size(11.0).color(ThemeTokens::TEXT_SECONDARY));
    });
}
