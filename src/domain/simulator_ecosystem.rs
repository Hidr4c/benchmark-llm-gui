use std::collections::HashMap;
use crate::domain::harness::{
    normalize_base_model_key, HarnessCategory, HarnessProfile, HarnessRun, HarnessSnapshotData,
};
use crate::domain::harness_theme::HarnessTheme;
use crate::domain::modality::ModelModality;
use crate::domain::model::ModelBenchmark;
use crate::domain::runtime::{LocalRuntimeProfile, RuntimeHardwareFilter};
use crate::domain::simulator::{GpuTier, HardwareRigConfig, SimTargetMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarnessMatchKind {
    DirectModelRun,
    PrimaryTheme,
    RelatedTheme,
}

#[derive(Debug, Clone)]
pub struct SimHarnessMatch {
    pub profile: HarnessProfile,
    pub match_kind: HarnessMatchKind,
    pub model_score_pct: Option<f32>,
    pub suite_label: String,
    pub matched_model_label: Option<String>,
    pub cost_usd: Option<f32>,
    pub relevance_score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuntimeSimFit {
    Optimal,
    Compatible,
    Limited,
}

impl RuntimeSimFit {
    pub fn label(&self, is_fr: bool) -> &'static str {
        match (self, is_fr) {
            (Self::Optimal, true) => "Optimisé",
            (Self::Optimal, false) => "Optimal",
            (Self::Compatible, true) => "Compatible",
            (Self::Compatible, false) => "Compatible",
            (Self::Limited, true) => "Alternatif",
            (Self::Limited, false) => "Fallback",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SimRuntimeMatch {
    pub profile: LocalRuntimeProfile,
    pub fit: RuntimeSimFit,
    pub fit_note: String,
    pub sim_score: f32,
}

/// Recommends the best AI harnesses for the selected model & simulated hardware setup.
pub fn recommend_harnesses_for_sim(
    harnesses: &HarnessSnapshotData,
    model: Option<&ModelBenchmark>,
    config: &HardwareRigConfig,
) -> Vec<SimHarnessMatch> {
    recommend_harnesses_for_goal(harnesses, model, config, None)
}

pub fn recommend_harnesses_for_goal(
    harnesses: &HarnessSnapshotData,
    model: Option<&ModelBenchmark>,
    config: &HardwareRigConfig,
    theme_override: Option<HarnessTheme>,
) -> Vec<SimHarnessMatch> {
    let target_theme = theme_override.unwrap_or_else(|| {
        model.map_or(HarnessTheme::DevCoding, |m| {
            HarnessTheme::from_model_context(m.modality, m.specialty)
        })
    });
    let secondary_theme = match target_theme {
        HarnessTheme::DevCoding => Some(HarnessTheme::LlmAgents),
        HarnessTheme::LlmAgents => Some(HarnessTheme::DevCoding),
        HarnessTheme::Video | HarnessTheme::ThreeD => Some(HarnessTheme::Image),
        _ => None,
    };

    let best_runs_by_harness = collect_model_runs(&harnesses.runs, model);
    let sim = config.simulate();
    let is_tight_local = model.is_some_and(|m| !m.is_cloud && m.vram_rec_gb > sim.usable_vram_gb);

    let mut out = Vec::new();
    for p in &harnesses.profiles {
        let key = p.name.to_lowercase();
        let direct = best_runs_by_harness.get(&key);

        let match_kind = if direct.is_some() {
            HarnessMatchKind::DirectModelRun
        } else if p.matches_theme(target_theme) {
            HarnessMatchKind::PrimaryTheme
        } else if secondary_theme.is_some_and(|st| p.matches_theme(st)) {
            HarnessMatchKind::RelatedTheme
        } else {
            continue;
        };

        let star_pts = ((p.stars.max(10) as f32).log10() * 8.0).clamp(0.0, 44.0);
        let prod_bonus = match p.category {
            HarnessCategory::CliAgent | HarnessCategory::IdeExtension | HarnessCategory::PipelineWorkflow => 12.0,
            HarnessCategory::ResearchScaffold => 0.0,
        };
        let local_bonus = if is_tight_local && p.category == HarnessCategory::CliAgent { 4.0 } else { 0.0 };

        let (model_score_pct, suite_label, matched_model_label, cost_usd, match_pts) = match direct {
            Some(r) => (
                Some(r.score_pct),
                r.suite.clone(),
                Some(r.model_name.clone()),
                r.cost_usd,
                200.0 + r.score_pct * 2.0,
            ),
            None => {
                let tier_bonus = if match_kind == HarnessMatchKind::PrimaryTheme { 90.0 } else { 30.0 };
                let bench_pts = p.best_score_pct.unwrap_or(0.0) * 1.1;
                let lbl = if p.runs_count > 0 {
                    format!("{} runs", p.runs_count)
                } else {
                    p.category.as_str().replace('_', " ")
                };
                (p.best_score_pct, lbl, None, None, tier_bonus + bench_pts)
            }
        };

        out.push(SimHarnessMatch {
            profile: p.clone(),
            match_kind,
            model_score_pct,
            suite_label,
            matched_model_label,
            cost_usd,
            relevance_score: match_pts + star_pts + prod_bonus + local_bonus,
        });
    }

    // Graceful fallback when cached DB only has Dev/LLM harnesses for a newly added media modality
    if out.is_empty() && !harnesses.profiles.is_empty() {
        out = harnesses.profiles.iter()
            .filter(|p| matches!(p.theme, HarnessTheme::Multimodal | HarnessTheme::LlmAgents | HarnessTheme::DevCoding))
            .map(|p| SimHarnessMatch {
                profile: p.clone(),
                match_kind: HarnessMatchKind::RelatedTheme,
                model_score_pct: p.best_score_pct,
                suite_label: if p.runs_count > 0 { format!("{} runs", p.runs_count) } else { p.category.as_str().replace('_', " ") },
                matched_model_label: None,
                cost_usd: None,
                relevance_score: 20.0 + ((p.stars.max(10) as f32).log10() * 8.0).clamp(0.0, 44.0),
            })
            .collect();
    }

    out.sort_by(|a, b| b.relevance_score.total_cmp(&a.relevance_score).then_with(|| b.profile.stars.cmp(&a.profile.stars)).then_with(|| a.profile.name.to_lowercase().cmp(&b.profile.name.to_lowercase())));
    out
}

/// Recommends the best local software runtimes for the simulated hardware rig and selected model.
pub fn recommend_runtimes_for_sim(
    runtimes: &[LocalRuntimeProfile],
    model: Option<&ModelBenchmark>,
    config: &HardwareRigConfig,
) -> Vec<SimRuntimeMatch> {
    recommend_runtimes_for_goal(runtimes, model, config, None)
}

pub fn recommend_runtimes_for_goal(
    runtimes: &[LocalRuntimeProfile],
    model: Option<&ModelBenchmark>,
    config: &HardwareRigConfig,
    modality_override: Option<ModelModality>,
) -> Vec<SimRuntimeMatch> {
    let sim = config.simulate();
    let is_apple_silicon = matches!(config.gpu, GpuTier::AppleM4_36G | GpuTier::AppleM4_128G) && config.vram_gb <= 192.0 && config.platform == crate::domain::hardware::HardwarePlatform::Workstation;
    let is_mobile_tier = matches!(config.gpu, GpuTier::SmartphoneMid | GpuTier::SmartphoneHigh | GpuTier::SmartphonePro | GpuTier::MicroIoT) && config.vram_gb <= 9.5;
    let has_discrete_gpu = config.vram_gb >= 6.8 || matches!(config.gpu, GpuTier::JetsonOrinNano);
    let is_server_mode = matches!(config.mode, SimTargetMode::HomeServerNas);
    let is_ultra_light = is_mobile_tier || sim.total_ai_capacity_gb <= 8.5;
    let modality = modality_override.unwrap_or_else(|| model.map_or(ModelModality::Text, |m| m.modality));
    let needs_ram_offload = model.is_some_and(|m| !m.is_cloud && has_discrete_gpu && m.vram_rec_gb > sim.usable_vram_gb);

    let mut out = Vec::with_capacity(runtimes.len());
    for r in runtimes {
        let low = format!("{} {} {}", r.name, r.category, r.description).to_lowercase();
        if low.contains("fine-tune") || low.contains("fine-tuning") || low.contains("finetun") || low.contains("reinforcement learning") {
            continue;
        }
        let apple_backends_only = !r.backends.is_empty()
            && r.backends.iter().all(|b| b.contains("MLX") || b.contains("Metal"));
        let hw_ok = if is_mobile_tier {
            r.matches_hardware(RuntimeHardwareFilter::SmartphoneOffGrid)
        } else if is_apple_silicon {
            r.matches_hardware(RuntimeHardwareFilter::AppleSilicon)
        } else if has_discrete_gpu {
            r.matches_hardware(RuntimeHardwareFilter::DesktopGpu) && !apple_backends_only
        } else {
            r.matches_hardware(RuntimeHardwareFilter::CpuAndEdge) && !apple_backends_only
        };

        let media_bonus = media_runtime_bonus(r, modality);
        let server_bonus = if is_server_mode && (r.category.to_lowercase().contains("server") || r.description.to_lowercase().contains("docker") || r.description.to_lowercase().contains("openai")) { 10.0 } else { 0.0 };
        let offload_bonus = if needs_ram_offload && r.supports_cpu_edge && (has_discrete_gpu || is_apple_silicon) { 8.0 } else { 0.0 };
        let mobile_bonus = if is_mobile_tier && r.supports_off_grid_mobile { 18.0 } else if is_ultra_light && r.supports_cpu_edge { 6.0 } else { 0.0 };
        let apple_bonus = if is_apple_silicon && r.backends.iter().any(|b| b.contains("MLX") || b.contains("Metal")) { 14.0 } else { 0.0 };

        let fit = if hw_ok && (!needs_ram_offload || r.supports_cpu_edge) && media_bonus >= 0.0 {
            RuntimeSimFit::Optimal
        } else if hw_ok || r.supports_cpu_edge || (is_apple_silicon && r.supports_apple_silicon) {
            RuntimeSimFit::Compatible
        } else {
            RuntimeSimFit::Limited
        };
        let fit_bonus = match fit { RuntimeSimFit::Optimal => 100.0, RuntimeSimFit::Compatible => 45.0, RuntimeSimFit::Limited => 0.0 };
        let sim_score = ((fit_bonus + r.rating_score() + server_bonus + offload_bonus + mobile_bonus + apple_bonus + media_bonus) * 10.0).round() / 10.0;
        let fit_note = build_fit_note(r, has_discrete_gpu, is_apple_silicon, needs_ram_offload, is_server_mode, is_ultra_light, modality);
        out.push(SimRuntimeMatch { profile: r.clone(), fit, fit_note, sim_score });
    }

    out.sort_by(|a, b| a.fit.cmp(&b.fit).then_with(|| b.sim_score.total_cmp(&a.sim_score)).then_with(|| b.profile.stars.cmp(&a.profile.stars)).then_with(|| a.profile.name.to_lowercase().cmp(&b.profile.name.to_lowercase())));
    out
}

fn collect_model_runs<'a>(runs: &'a [HarnessRun], model: Option<&ModelBenchmark>) -> HashMap<String, &'a HarnessRun> {
    let mut best: HashMap<String, &'a HarnessRun> = HashMap::new();
    let Some(m) = model else { return best; };
    let (name_k, root_k) = (normalize_base_model_key(&m.name), normalize_base_model_key(&m.root_model_name()));
    let tail_k = m.id.split('/').last().map(normalize_base_model_key).unwrap_or_default();

    for r in runs {
        let rk = r.model_key.as_str();
        if rk.is_empty() || r.score_pct <= 0.0 { continue; }
        let exact = rk == name_k || rk == tail_k || (!root_k.is_empty() && rk == root_k);
        let fuzzy = !exact && root_k.len() >= 5 && (rk.starts_with(&root_k) || root_k.starts_with(rk));
        if exact || fuzzy {
            best.entry(r.harness_name.to_lowercase())
                .and_modify(|prev| if r.score_pct > prev.score_pct { *prev = r; })
                .or_insert(r);
        }
    }
    best
}

fn media_runtime_bonus(r: &LocalRuntimeProfile, modality: ModelModality) -> f32 {
    if matches!(modality, ModelModality::Text | ModelModality::Multimodal | ModelModality::Embedding) {
        return 0.0;
    }
    let blob = format!("{} {} {}", r.name, r.category, r.description).to_lowercase();
    let hit = match modality {
        ModelModality::ImageGen => ["comfy", "diffus", "stable diffusion", "image", "webui"].iter().any(|k| blob.contains(k)),
        ModelModality::VideoGen => ["comfy", "video", "diffus", "animate"].iter().any(|k| blob.contains(k)),
        ModelModality::ThreeDGen => ["comfy", "3d", "mesh", "gaussian"].iter().any(|k| blob.contains(k)),
        ModelModality::AudioSpeech => ["whisper", "tts", "audio", "speech", "voice", "comfy"].iter().any(|k| blob.contains(k)),
        ModelModality::MusicGen => ["music", "audio", "comfy", "audiocraft", "diffusion"].iter().any(|k| blob.contains(k)),
        _ => false,
    };
    if hit { 36.0 } else { -24.0 }
}

fn build_fit_note(
    r: &LocalRuntimeProfile,
    has_gpu: bool,
    is_apple: bool,
    hybrid_offload: bool,
    is_server: bool,
    is_ultra_light: bool,
    modality: ModelModality,
) -> String {
    let mut parts = Vec::new();
    if is_apple && r.supports_apple_silicon {
        parts.push("Apple MLX/Metal");
    } else if has_gpu && r.supports_desktop_gpu {
        parts.push(if hybrid_offload { "GPU+RAM" } else { "GPU" });
    } else if r.supports_cpu_edge {
        parts.push("CPU/Edge");
    }
    if is_ultra_light && r.supports_off_grid_mobile {
        parts.push("Off-Grid");
    }
    if is_server && r.category.to_lowercase().contains("server") {
        parts.push("Server API");
    }
    if !matches!(modality, ModelModality::Text | ModelModality::Embedding) && media_runtime_bonus(r, modality) > 0.0 {
        parts.push(modality.tag_short());
    }
    if parts.is_empty() {
        r.platforms.first().cloned().unwrap_or_else(|| "General".into())
    } else {
        parts.join(" | ")
    }
}
