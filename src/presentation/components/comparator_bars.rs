use eframe::egui;
use crate::domain::comparator::{HardwareComparator, ModelHardwareMetrics};
use crate::domain::modality::ModelModality;
use crate::domain::model::ModelBenchmark;
use crate::domain::simulator::HardwareRigConfig;
use crate::presentation::i18n::Language;
use crate::presentation::theme::ThemeTokens;

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() > max_chars {
        format!("{}...", text.chars().take(max_chars - 2).collect::<String>())
    } else {
        text.to_string()
    }
}

pub fn render_thematic_dual_bars(
    ui: &mut egui::Ui,
    m1_opt: Option<(&ModelBenchmark, &ModelHardwareMetrics)>,
    m2_opt: Option<(&ModelBenchmark, &ModelHardwareMetrics)>,
    rig: &HardwareRigConfig,
    lang: Language,
) {
    let (m1, met1) = match m1_opt {
        Some(pair) => pair,
        None => return,
    };
    let (m2, met2) = match m2_opt {
        Some(pair) => pair,
        None => return,
    };
    let is_fr = lang == Language::French;
    let cg = lang.comp_guide();
    let comparable = HardwareComparator::are_modalities_comparable(m1.modality, m2.modality);

    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            let hdr = if is_fr { "COMPARAISON THEMATIQUE DUEL FACE-A-FACE (BARRES SUPERPOSEES)" } else { "HEAD-TO-HEAD THEMATIC DUEL (STACKED BARS)" };
            ui.label(egui::RichText::new(hdr).strong().size(13.5).color(ThemeTokens::PRIMARY));
            ui.label(egui::RichText::new(format!("[{}]", m1.modality.tag_short())).strong().size(11.0).color(ThemeTokens::modality_color(m1.modality)));
            ui.label(egui::RichText::new("vs").size(11.0).color(ThemeTokens::TEXT_MUTED));
            ui.label(egui::RichText::new(format!("[{}]", m2.modality.tag_short())).strong().size(11.0).color(ThemeTokens::modality_color(m2.modality)));
            let hw_lbl = if is_fr { format!("(Matériel : {})", rig.gpu.label()) } else { format!("(Hardware: {})", rig.gpu.label()) };
            ui.label(egui::RichText::new(hw_lbl).size(11.5).color(ThemeTokens::TEXT_MUTED));
        });
        if !comparable {
            ui.add(egui::Label::new(egui::RichText::new(format!("[!] {}", cg.mismatch_pillars_note)).size(11.0).color(ThemeTokens::WARNING)).wrap());
        }

        ui.add_space(4.0);

        // Pillar 1: Intelligence / Calibrated Domain Score
        let int1 = met1.intelligence_score;
        let int2 = met2.intelligence_score;
        let int_delta = int1 - int2;
        let int_winner_text = if !comparable {
            if is_fr {
                format!("Score indicatif non comparable directement : [{}] {:.1} vs [{}] {:.1} pts", m1.modality.tag_short(), int1, m2.modality.tag_short(), int2)
            } else {
                format!("Non-equivalent cross-domain scores: [{}] {:.1} vs [{}] {:.1} pts", m1.modality.tag_short(), int1, m2.modality.tag_short(), int2)
            }
        } else if int_delta.abs() < 0.5 {
            if is_fr { "Egalité parfaite sur le score global".into() } else { "Equal global score".into() }
        } else if int_delta > 0.0 {
            if is_fr {
                format!("[Gagnant : #1] +{:.1} pts (+{:.0}%) sur le score global calibré", int_delta, (int_delta / int2.max(1.0)) * 100.0)
            } else {
                format!("[Winner: #1] +{:.1} pts (+{:.0}%) global calibrated score", int_delta, (int_delta / int2.max(1.0)) * 100.0)
            }
        } else {
            if is_fr {
                format!("[Gagnant : #2] +{:.1} pts (+{:.0}%) sur le score global calibré", -int_delta, (-int_delta / int1.max(1.0)) * 100.0)
            } else {
                format!("[Winner: #2] +{:.1} pts (+{:.0}%) global calibrated score", -int_delta, (-int_delta / int1.max(1.0)) * 100.0)
            }
        };
        let p1_title = if is_fr { "1. Score Global Calibré" } else { "1. Global Calibrated Score" };
        let p1_tip = if is_fr { "Score Calibré de Référence (0 - 100)" } else { "Calibrated Domain Reference Score (0 - 100)" };
        render_theme_card(
            ui, p1_title, p1_tip,
            &met1.model_name, m1.modality, int1, 100.0, format!("{:.1} / 100", int1),
            &met2.model_name, m2.modality, int2, 100.0, format!("{:.1} / 100", int2),
            &int_winner_text, comparable && int_delta > 0.5, comparable && int_delta < -0.5, is_fr,
        );

        ui.add_space(3.0);

        // Pillar 2: Vitesse & Débit
        let tps1 = met1.estimated_tps;
        let tps2 = met2.estimated_tps;
        let speed_ratio = if tps1 >= tps2 { tps1 / tps2.max(1.0) } else { tps2 / tps1.max(1.0) };
        let speed_winner_text = if (tps1 - tps2).abs() < 5.0 {
            if is_fr { "Débit quasi-identique".into() } else { "Nearly identical speed".into() }
        } else if tps1 > tps2 {
            if is_fr {
                format!("[Gagnant : #1] {:.1}x plus rapide ({:.0} vs {:.0} tok/s) - Réponse en {:.1}s vs {:.1}s", speed_ratio, tps1, tps2, met1.sec_per_200_words, met2.sec_per_200_words)
            } else {
                format!("[Winner: #1] {:.1}x faster ({:.0} vs {:.0} tok/s) - Response in {:.1}s vs {:.1}s", speed_ratio, tps1, tps2, met1.sec_per_200_words, met2.sec_per_200_words)
            }
        } else {
            if is_fr {
                format!("[Gagnant : #2] {:.1}x plus rapide ({:.0} vs {:.0} tok/s) - Réponse en {:.1}s vs {:.1}s", speed_ratio, tps2, tps1, met2.sec_per_200_words, met1.sec_per_200_words)
            } else {
                format!("[Winner: #2] {:.1}x faster ({:.0} vs {:.0} tok/s) - Response in {:.1}s vs {:.1}s", speed_ratio, tps2, tps1, met2.sec_per_200_words, met1.sec_per_200_words)
            }
        };
        let max_tps = tps1.max(tps2).max(100.0);
        let p2_title = if is_fr { "2. Vitesse & Débit" } else { "2. Speed & Throughput" };
        let p2_tip = if is_fr { "Vitesse Réelle Projetée sur ce GPU (Tokens par seconde et latence estimée)" } else { "Projected Speed on this GPU (Tokens per sec and latency)" };
        render_theme_card(
            ui, p2_title, p2_tip,
            &met1.model_name, m1.modality, tps1, max_tps, format!("{:.0} tok/s ({:.1}s / 200m)", tps1, met1.sec_per_200_words),
            &met2.model_name, m2.modality, tps2, max_tps, format!("{:.0} tok/s ({:.1}s / 200m)", tps2, met2.sec_per_200_words),
            &speed_winner_text, tps1 > tps2 + 5.0, tps2 > tps1 + 5.0, is_fr,
        );

        ui.add_space(3.0);

        // Pillar 3: Empreinte VRAM
        let total_vram = (rig.gpu.vram_gb() - 0.6).max(1.0);
        let unit_gb = if is_fr { "Go" } else { "GB" };
        let vram1_text = if met1.is_cloud {
            if is_fr { "0.0 Go (Cloud API - Zéro VRAM)".into() } else { "0.0 GB (Cloud API - Zero VRAM)".into() }
        } else {
            format!("{:.1} {} ({:.0}%) - {}", met1.vram_usage_gb, unit_gb, (met1.vram_usage_gb / total_vram) * 100.0, if met1.fits_pure_vram { "VRAM OK" } else { "RAM" })
        };
        let vram2_text = if met2.is_cloud {
            if is_fr { "0.0 Go (Cloud API - Zéro VRAM)".into() } else { "0.0 GB (Cloud API - Zero VRAM)".into() }
        } else {
            format!("{:.1} {} ({:.0}%) - {}", met2.vram_usage_gb, unit_gb, (met2.vram_usage_gb / total_vram) * 100.0, if met2.fits_pure_vram { "VRAM OK" } else { "RAM" })
        };
        let vram_winner_text = if met1.vram_usage_gb < met2.vram_usage_gb {
            if is_fr { format!("[Modèle le plus sobre : #1] Laisse +{:.1} Go de mémoire libre face à #2", met2.vram_usage_gb - met1.vram_usage_gb) } else { format!("[Most lightweight model: #1] Leaves +{:.1} GB free VRAM headroom vs #2", met2.vram_usage_gb - met1.vram_usage_gb) }
        } else if met2.vram_usage_gb < met1.vram_usage_gb {
            if is_fr { format!("[Modèle le plus sobre : #2] Laisse +{:.1} Go de mémoire libre face à #1", met1.vram_usage_gb - met2.vram_usage_gb) } else { format!("[Most lightweight model: #2] Leaves +{:.1} GB free VRAM headroom vs #1", met1.vram_usage_gb - met2.vram_usage_gb) }
        } else {
            if is_fr { "Empreinte mémoire équivalente".into() } else { "Equal memory footprint".into() }
        };
        let p3_title = if is_fr { "3. Empreinte VRAM" } else { "3. VRAM Footprint" };
        let vram_tooltip = if is_fr { format!("Stabilité Mémoire & Consommation VRAM (Capacité Matériel : {:.1} Go)", rig.gpu.vram_gb()) } else { format!("Memory Stability & VRAM Usage (Hardware Capacity: {:.1} GB)", rig.gpu.vram_gb()) };
        render_theme_card(
            ui, p3_title, &vram_tooltip,
            &met1.model_name, m1.modality, met1.vram_usage_gb, total_vram, vram1_text,
            &met2.model_name, m2.modality, met2.vram_usage_gb, total_vram, vram2_text,
            &vram_winner_text, met1.vram_usage_gb < met2.vram_usage_gb, met2.vram_usage_gb < met1.vram_usage_gb, is_fr,
        );

        ui.add_space(3.0);

        // Pillar 4: Domain-Adaptive Capability (Code vs ImageBench vs VideoBench vs AudioBench)
        let (lbl1, val1) = HardwareComparator::domain_pillar_info(m1, is_fr);
        let (lbl2, val2) = HardwareComparator::domain_pillar_info(m2, is_fr);
        let dom_delta = val1 - val2;
        let dom_title = if !comparable {
            cg.domain_pillar_mixed_title.to_string()
        } else if HardwareComparator::is_text_or_vision(m1.modality) && HardwareComparator::is_text_or_vision(m2.modality) {
            "4. Code & Dev".to_string()
        } else {
            format!("4. {}", lbl1)
        };
        let dom_winner_text = if !comparable {
            if is_fr {
                format!("Bancs non comparables : #1 [{}] = {:.1}/100  |  #2 [{}] = {:.1}/100", lbl1, val1, lbl2, val2)
            } else {
                format!("Distinct domain benches: #1 [{}] = {:.1}/100  |  #2 [{}] = {:.1}/100", lbl1, val1, lbl2, val2)
            }
        } else if dom_delta.abs() < 0.5 {
            if is_fr { "Performances spécialisées équivalentes".into() } else { "Equal domain specialty score".into() }
        } else if dom_delta > 0.0 {
            if is_fr { format!("[Gagnant : #1] +{:.1} pts sur {}", dom_delta, lbl1) } else { format!("[Winner: #1] +{:.1} pts on {}", dom_delta, lbl1) }
        } else {
            if is_fr { format!("[Gagnant : #2] +{:.1} pts sur {}", -dom_delta, lbl2) } else { format!("[Winner: #2] +{:.1} pts on {}", -dom_delta, lbl2) }
        };
        let p4_tip = if is_fr { "Score métier du domaine (Code SWE-Bench, ImageBench, VideoBench ou AudioBench selon le type)" } else { "Domain-specific benchmark (SWE-Bench, ImageBench, VideoBench or AudioBench by model type)" };
        render_theme_card(
            ui, &dom_title, p4_tip,
            &met1.model_name, m1.modality, val1, 100.0, format!("{:.1} / 100", val1),
            &met2.model_name, m2.modality, val2, 100.0, format!("{:.1} / 100", val2),
            &dom_winner_text, comparable && dom_delta > 0.5, comparable && dom_delta < -0.5, is_fr,
        );

        ui.add_space(3.0);

        // Pillar 5: Efficience
        let eff1 = met1.lightness_ratio;
        let eff2 = met2.lightness_ratio;
        let eff_ratio = if eff1 >= eff2 { eff1 / eff2.max(0.1) } else { eff2 / eff1.max(0.1) };
        let eff_winner_text = if (eff1 - eff2).abs() < 0.5 {
            if is_fr { "Rendement équivalent".into() } else { "Equal efficiency".into() }
        } else if eff1 > eff2 {
            if is_fr { format!("[Gagnant : #1] {:.1}x plus sobre par Go de mémoire (Maximise l'intelligence utile)", eff_ratio) } else { format!("[Winner: #1] {:.1}x higher efficiency per GB of VRAM", eff_ratio) }
        } else {
            if is_fr { format!("[Gagnant : #2] {:.1}x plus sobre par Go de mémoire (Maximise l'intelligence utile)", eff_ratio) } else { format!("[Winner: #2] {:.1}x higher efficiency per GB of VRAM", eff_ratio) }
        };
        let max_eff = eff1.max(eff2).max(20.0);
        let p5_title = if is_fr { "5. Efficience" } else { "5. Efficiency" };
        let p5_tip = if is_fr { "Rendement Efficience (Points par Go de taille mémoire)" } else { "Efficiency Ratio (Score points per GB of memory footprint)" };
        let unit_eff = if is_fr { "pts/Go" } else { "pts/GB" };
        render_theme_card(
            ui, p5_title, p5_tip,
            &met1.model_name, m1.modality, eff1, max_eff, format!("{:.1} {} ({:.1} {})", eff1, unit_eff, m1.size_gb, unit_gb),
            &met2.model_name, m2.modality, eff2, max_eff, format!("{:.1} {} ({:.1} {})", eff2, unit_eff, m2.size_gb, unit_gb),
            &eff_winner_text, comparable && eff1 > eff2 + 0.5, comparable && eff2 > eff1 + 0.5, is_fr,
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn render_theme_card(
    ui: &mut egui::Ui,
    title: &str,
    tooltip: &str,
    name1: &str, mod1: ModelModality, val1: f32, max1: f32, text1: String,
    name2: &str, mod2: ModelModality, val2: f32, max2: f32, text2: String,
    winner_text: &str,
    w1: bool, w2: bool,
    is_fr: bool,
) {
    egui::Frame::group(ui.style())
        .fill(ThemeTokens::BG_CARD)
        .stroke(egui::Stroke::new(1.0, ThemeTokens::BG_PANEL))
        .inner_margin(egui::Margin::symmetric(12.0, 8.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(title).strong().size(13.5).color(ThemeTokens::TEXT_PRIMARY)).on_hover_text(tooltip);
                ui.label(egui::RichText::new("[i]").size(11.5).color(ThemeTokens::PRIMARY)).on_hover_text(tooltip);
            });
            ui.add_space(4.0);

            let common_max = max1.max(max2).max(0.1);
            let pct1 = (val1 / common_max).clamp(0.0, 1.0);
            let pct2 = (val2 / common_max).clamp(0.0, 1.0);

            let col0_w = 240.0;
            let col1_w = 180.0;
            let spacing_x = 10.0;
            let bar_w = (ui.available_width() - col0_w - col1_w - spacing_x * 2.0 - 4.0).max(100.0);
            let best_tag = if is_fr { "[MEILLEUR]" } else { "[BEST]" };

            // Row 1: Model #1 (Cyan)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(spacing_x, 0.0);
                let (rect0, _) = ui.allocate_exact_size(egui::vec2(col0_w, 20.0), egui::Sense::hover());
                let mut ui0 = ui.new_child(egui::UiBuilder::new().max_rect(rect0).layout(egui::Layout::left_to_right(egui::Align::Center)));
                ui0.label(egui::RichText::new("[#1]").color(ThemeTokens::CYAN_EDGE).strong().size(12.0));
                ui0.label(egui::RichText::new(format!("[{}]", mod1.tag_short())).color(ThemeTokens::modality_color(mod1)).strong().size(10.0));
                let short_name1 = truncate_chars(name1, 15);
                ui0.label(egui::RichText::new(short_name1).strong().size(12.0)).on_hover_text(name1);
                if w1 { ui0.label(egui::RichText::new(best_tag).color(ThemeTokens::SUCCESS).strong().size(10.0)); }

                let (rect1, _) = ui.allocate_exact_size(egui::vec2(col1_w, 20.0), egui::Sense::hover());
                let mut ui1 = ui.new_child(egui::UiBuilder::new().max_rect(rect1).layout(egui::Layout::left_to_right(egui::Align::Center)));
                ui1.label(egui::RichText::new(&text1).size(11.5).color(ThemeTokens::CYAN_EDGE).strong());

                ui.add(egui::ProgressBar::new(pct1).desired_width(bar_w).fill(ThemeTokens::CYAN_EDGE).animate(false));
            });

            ui.add_space(3.0);

            // Row 2: Model #2 (Gold)
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(spacing_x, 0.0);
                let (rect0, _) = ui.allocate_exact_size(egui::vec2(col0_w, 20.0), egui::Sense::hover());
                let mut ui0 = ui.new_child(egui::UiBuilder::new().max_rect(rect0).layout(egui::Layout::left_to_right(egui::Align::Center)));
                ui0.label(egui::RichText::new("[#2]").color(ThemeTokens::GOLD_5090).strong().size(12.0));
                ui0.label(egui::RichText::new(format!("[{}]", mod2.tag_short())).color(ThemeTokens::modality_color(mod2)).strong().size(10.0));
                let short_name2 = truncate_chars(name2, 15);
                ui0.label(egui::RichText::new(short_name2).strong().size(12.0)).on_hover_text(name2);
                if w2 { ui0.label(egui::RichText::new(best_tag).color(ThemeTokens::SUCCESS).strong().size(10.0)); }

                let (rect1, _) = ui.allocate_exact_size(egui::vec2(col1_w, 20.0), egui::Sense::hover());
                let mut ui1 = ui.new_child(egui::UiBuilder::new().max_rect(rect1).layout(egui::Layout::left_to_right(egui::Align::Center)));
                ui1.label(egui::RichText::new(&text2).size(11.5).color(ThemeTokens::GOLD_5090).strong());

                ui.add(egui::ProgressBar::new(pct2).desired_width(bar_w).fill(ThemeTokens::GOLD_5090).animate(false));
            });

            ui.add_space(4.0);
            ui.add(egui::Label::new(egui::RichText::new(winner_text).color(ThemeTokens::TEXT_SECONDARY).size(11.5)).wrap());
        });
}
