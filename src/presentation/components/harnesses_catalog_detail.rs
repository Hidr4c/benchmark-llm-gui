use eframe::egui;
use crate::domain::harness::{HarnessProfile, HarnessSnapshotData};
use crate::presentation::theme::ThemeTokens;

pub fn extract_harness_col(col_idx: usize, p: &HarnessProfile, orig_rank: usize, is_fr: bool) -> String {
    match col_idx {
        0 => format!("#{orig_rank}"),
        1 => format!("{} {} {}", p.name, p.org, p.description),
        2 => format!("{} {}", p.theme.short_tag(), p.theme.label(is_fr)),
        3 => p.category.label(is_fr).to_string(),
        4 => p.best_score_pct.map_or_else(|| "-".into(), |v| format!("{v:.1}")),
        5 => p.avg_score_pct.map_or_else(|| "-".into(), |v| format!("{v:.1}")),
        6 => p.runs_count.to_string(),
        7 => p.stars.to_string(),
        _ => String::new(),
    }
}

pub fn collect_harness_suggestions(col_idx: usize, rows: &[&HarnessProfile], is_fr: bool) -> Vec<String> {
    match col_idx {
        0 => (1..=rows.len().min(200)).map(|i| format!("#{i}")).collect(),
        1 => rows.iter().map(|p| p.name.clone()).collect(),
        _ => rows.iter().enumerate().map(|(i, p)| extract_harness_col(col_idx, p, i + 1, is_fr)).collect(),
    }
}

pub fn render_harness_runs_detail(
    ui: &mut egui::Ui,
    data: &HarnessSnapshotData,
    harness_name: &str,
    sel_harn: &mut Option<String>,
    is_fr: bool,
) {
    let mut runs: Vec<_> = data.runs.iter().filter(|r| r.harness_name.eq_ignore_ascii_case(harness_name)).collect();
    runs.sort_by(|a, b| b.score_pct.total_cmp(&a.score_pct).then_with(|| a.model_name.cmp(&b.model_name)));
    ui.add_space(6.0);
    egui::Frame::group(ui.style()).fill(ThemeTokens::BG_CARD).stroke(egui::Stroke::new(1.0, ThemeTokens::CYAN_EDGE)).inner_margin(8.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.strong(egui::RichText::new(format!("{} ({} runs)", harness_name, runs.len())).color(ThemeTokens::GOLD_5090));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("X").clicked() { *sel_harn = None; }
            });
        });
        if runs.is_empty() {
            ui.label(egui::RichText::new(if is_fr { "Aucun run public indexé pour ce harnais (suivi GitHub actif)." } else { "No public benchmark run indexed yet (tracked via GitHub)." }).size(11.5).color(ThemeTokens::TEXT_MUTED));
        } else {
            egui::ScrollArea::vertical().id_salt("harn_detail_runs_scroll").max_height(130.0).show(ui, |ui| {
                for r in runs {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{:.1}%", r.score_pct)).strong().color(ThemeTokens::SUCCESS));
                        ui.label(egui::RichText::new(&r.model_name).strong());
                        ui.label(egui::RichText::new(format!("[{}]", r.suite)).size(11.0).color(ThemeTokens::TEXT_MUTED));
                    });
                }
            });
        }
    });
}
