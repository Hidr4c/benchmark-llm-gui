use eframe::egui;
use crate::domain::specialty::DomainSpecialty;
use crate::presentation::filtering::{FilterState, ModalityFilter, SpecialtyFilter};
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

/// Renders an Arena-inspired quick domain strip inside the Models tab for zero-jargon navigation.
pub fn render_domain_chip_bar(ui: &mut egui::Ui, filters: &mut FilterState, lang: Language) {
    let is_fr = lang == Language::French;
    ui.add_space(4.0);
    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_PANEL)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::BORDER_MUTED))
        .inner_margin(egui::Margin::symmetric(8.0, 5.0))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 16.0).max(240.0));
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(if is_fr { "Domaines :" } else { "Domains:" })
                        .size(11.0)
                        .strong()
                        .color(ThemeTokens::GOLD_5090),
                );
                let all_active = filters.specialty == SpecialtyFilter::All;
                let all_txt = egui::RichText::new(if is_fr { "Tous" } else { "All" })
                    .size(11.0)
                    .strong()
                    .color(if all_active { ThemeTokens::TEXT_PRIMARY } else { ThemeTokens::CYAN_EDGE });
                if ui.selectable_label(all_active, all_txt).clicked() {
                    filters.specialty = SpecialtyFilter::All;
                    filters.modality = ModalityFilter::All;
                }

                for (g_idx, (_hdr, specs)) in DomainSpecialty::filter_groups(is_fr).iter().enumerate() {
                    if g_idx > 0 {
                        ui.separator();
                    }
                    for &s in *specs {
                        let active = filters.specialty == SpecialtyFilter::Specific(s);
                        let (r, g, b) = s.badge_color_rgb();
                        let txt = egui::RichText::new(s.badge_text())
                            .size(11.0)
                            .strong()
                            .color(if active { ThemeTokens::TEXT_PRIMARY } else { egui::Color32::from_rgb(r, g, b) });
                        let tip = format!(
                            "{}\n{}",
                            if is_fr { s.label_fr() } else { s.label_en() },
                            s.description(is_fr)
                        );
                        if ui.selectable_label(active, txt).on_hover_text(tip).clicked() {
                            filters.specialty = SpecialtyFilter::Specific(s);
                            filters.modality = ModalityFilter::All;
                        }
                    }
                }
            });
        });
}
