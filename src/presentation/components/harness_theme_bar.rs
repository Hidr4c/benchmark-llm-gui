use eframe::egui;
use crate::domain::harness::HarnessProfile;
use crate::domain::harness_theme::HarnessTheme;
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

/// Renders clickable model-domain theme chips with live counts for the AI Harnesses tab.
pub fn render_harness_theme_bar(
    ui: &mut egui::Ui,
    active_theme: &mut Option<HarnessTheme>,
    profiles: &[HarnessProfile],
    lang: Language,
) {
    let eco = lang.eco();
    let is_fr = lang == Language::French;
    let total = profiles.len();

    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(if is_fr { "Thème :" } else { "Theme:" }).size(11.5).strong().color(ThemeTokens::TEXT_MUTED));
        let all_lbl = format!("{} ({total})", eco.harn_theme_all);
        if ui.selectable_label(active_theme.is_none(), egui::RichText::new(all_lbl).strong()).clicked() {
            *active_theme = None;
        }
        for theme in HarnessTheme::all() {
            let cnt = profiles.iter().filter(|p| p.matches_theme(theme)).count();
            let is_sel = *active_theme == Some(theme);
            let color = ThemeTokens::harness_theme_color(theme);
            let label = format!("[{}] {} ({cnt})", theme.short_tag(), theme.label(is_fr));
            let text = egui::RichText::new(label).size(11.5).strong().color(if is_sel { color } else { ThemeTokens::TEXT_SECONDARY });
            if ui.selectable_label(is_sel, text).clicked() {
                *active_theme = if is_sel { None } else { Some(theme) };
            }
        }
    });
}
