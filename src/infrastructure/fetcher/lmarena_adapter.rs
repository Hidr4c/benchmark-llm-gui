use std::collections::{HashMap, HashSet};
use crate::domain::modality::ModelModality;
use crate::domain::model::{BenchmarkScores, ModelBenchmark};
use crate::domain::source_leaderboard::{
    build_source_leaderboard, SourceLeaderboard, SourceLeaderboardEntry,
};
use crate::domain::specialty::DomainSpecialty;
use super::helpers::{canonicalize_provider_slug, extract_dynamic_family, normalize_arena_key};
use super::lmarena_parquet::{
    fetch_arena_parquet_config, ArenaRow, ArenaSliceSpec, ARENA_CONFIGS, ARENA_EXTRA_SLICES, ARENA_SLICES,
};

#[derive(Debug, Clone, Default)]
pub struct ArenaTrackScore {
    pub display_name: String,
    pub org: String,
    pub is_proprietary: bool,
    pub score_text: Option<f32>,
    pub score_image: Option<f32>,
    pub score_video: Option<f32>,
    pub score_vision: Option<f32>,
    pub score_webdev: Option<f32>,
    pub score_agentic: Option<f32>,
    pub score_math: Option<f32>,
    pub score_search: Option<f32>,
    pub year: Option<u16>,
    pub dominant_modality: ModelModality,
}

pub struct LmArenaAdapter {
    client: reqwest::Client,
}

impl LmArenaAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    pub async fn fetch_all_tracks_with_boards(&self) -> (HashMap<String, ArenaTrackScore>, Vec<SourceLeaderboard>) {
        let fetched = super::helpers::join_indexed(
            ARENA_CONFIGS.iter().map(|cfg| fetch_arena_parquet_config(self.client.clone(), cfg))
        ).await;

        let mut by_cfg: HashMap<&'static str, Vec<ArenaRow>> = HashMap::new();
        for (cfg, rows) in ARENA_CONFIGS.iter().zip(fetched) {
            if let Some(vec_rows) = rows {
                if !vec_rows.is_empty() { by_cfg.insert(*cfg, vec_rows); }
            }
        }

        let mut map: HashMap<String, ArenaTrackScore> = HashMap::new();
        let mut boards = Vec::new();
        for spec in ARENA_SLICES.iter().chain(ARENA_EXTRA_SLICES.iter()) {
            let Some(rows) = by_cfg.get(spec.config) else { continue; };
            if let Some(lb) = Self::ingest_slice(&mut map, rows, spec) {
                boards.push(lb);
            }
        }
        (map, boards)
    }

    pub async fn fetch_all_tracks(&self) -> HashMap<String, ArenaTrackScore> {
        self.fetch_all_tracks_with_boards().await.0
    }

    fn ingest_slice(
        map: &mut HashMap<String, ArenaTrackScore>,
        rows: &[ArenaRow],
        spec: &ArenaSliceSpec,
    ) -> Option<SourceLeaderboard> {
        let valid: Vec<&ArenaRow> = rows.iter().filter(|r| {
            r.category.as_deref().is_none_or(|c| c == spec.sub_category)
                && r.model_name.is_some()
                && r.rating.or(r.index_score).or(r.score).is_some()
        }).collect();
        if valid.is_empty() { return None; }

        let vals: Vec<f64> = valid.iter().filter_map(|r| r.rating.or(r.index_score).or(r.score)).collect();
        let min_v = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = (max_v - min_v).max(if max_v <= 2.0 { 0.05 } else { 40.0 });

        let mut seen_models = HashSet::new();
        let mut lb_entries = Vec::with_capacity(valid.len());
        for r in valid {
            let Some(name) = r.model_name.as_deref() else { continue; };
            if !seen_models.insert(name.to_lowercase()) { continue; }
            let Some(raw) = r.rating.or(r.index_score).or(r.score) else { continue; };
            let votes = r.vote_count.or(r.session_count).unwrap_or(500.0).max(1.0);
            let conf_shrink = (votes / (votes + 120.0)).clamp(0.85, 1.0);
            let norm_ratio = ((raw - min_v) / span).clamp(0.0, 1.0);
            let cal = spec.floor + (spec.ceil - spec.floor) * norm_ratio * conf_shrink;
            let score = ((cal * 10.0).round() / 10.0) as f32;

            let key = normalize_arena_key(name);
            let org_raw = r.organization.as_deref().unwrap_or("Unknown").to_string();
            if key.len() >= 2 && !spec.enrich_kind.is_empty() {
                let mod_hint = match spec.enrich_kind {
                    "image" => ModelModality::ImageGen,
                    "video" => ModelModality::VideoGen,
                    "vision" => ModelModality::Multimodal,
                    _ => ModelModality::Text,
                };
                let year = r.leaderboard_publish_date.as_deref().and_then(|d| d.get(0..4)).and_then(|y| y.parse::<u16>().ok());
                let is_open_lic = r.license.as_deref().is_some_and(|l| {
                    let low = l.to_lowercase();
                    low.contains("mit") || low.contains("apache") || low.contains("open")
                        || low.contains("llama") || low.contains("gemma") || low.contains("qwen")
                        || low.contains("cc-by") || low.contains("bsd") || low.contains("weights")
                });
                let is_prop = !is_open_lic;
                let entry = map.entry(key).or_insert_with(|| ArenaTrackScore {
                    display_name: name.to_string(),
                    org: org_raw.clone(),
                    is_proprietary: is_prop,
                    year,
                    dominant_modality: mod_hint,
                    ..Default::default()
                });
                if !is_prop { entry.is_proprietary = false; }
                match spec.enrich_kind {
                    "text" => entry.score_text = Some(entry.score_text.map_or(score, |p| p.max(score))),
                    "image" => { entry.score_image = Some(entry.score_image.map_or(score, |p| p.max(score))); entry.dominant_modality = ModelModality::ImageGen; }
                    "video" => { entry.score_video = Some(entry.score_video.map_or(score, |p| p.max(score))); entry.dominant_modality = ModelModality::VideoGen; }
                    "vision" => entry.score_vision = Some(entry.score_vision.map_or(score, |p| p.max(score))),
                    "webdev" => entry.score_webdev = Some(entry.score_webdev.map_or(score, |p| p.max(score))),
                    "agentic" => entry.score_agentic = Some(entry.score_agentic.map_or(score, |p| p.max(score))),
                    "math" => entry.score_math = Some(entry.score_math.map_or(score, |p| p.max(score))),
                    "search" => entry.score_search = Some(entry.score_search.map_or(score, |p| p.max(score))),
                    _ => {}
                }
            }

            let (raw_disp, unit) = if r.rating.is_some() {
                ((raw as f32 * 10.0).round() / 10.0, "ELO")
            } else if r.score.is_some() && max_v <= 2.0 {
                (((raw * 100.0) as f32 * 10.0).round() / 10.0, "%")
            } else {
                ((raw as f32 * 10.0).round() / 10.0, "Index")
            };
            let note = match (r.cost_per_task_p50, r.output_tokens_per_task_p50) {
                (Some(c), Some(tok)) => Some(format!("{votes:.0} runs | ${c:.2}/task | {:.0}k tok", tok / 1000.0)),
                (Some(c), None) => Some(format!("{votes:.0} runs | ${c:.2}/task")),
                _ => Some(format!("{votes:.0} votes")),
            };

            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: name.to_string(),
                model_id: None,
                provider_or_org: Some(canonicalize_provider_slug(&org_raw)),
                raw_score: raw_disp,
                normalized_score: score,
                unit_label: unit.into(),
                detail_note: note,
            });
        }
        (!lb_entries.is_empty()).then(|| build_source_leaderboard(
            spec.source_id,
            spec.title,
            spec.cat,
            spec.metric,
            "https://arena.ai/leaderboard",
            false,
            lb_entries,
        ))
    }

    fn estimate_open_weights_gb(key: &str) -> (f32, f32) {
        let mut max_params_b: Option<f32> = None;
        let bytes = key.as_bytes();
        for i in 0..bytes.len() {
            if bytes[i] == b'b' && i > 0 && bytes[i - 1].is_ascii_digit() {
                let mut start = i;
                while start > 0 && bytes[start - 1].is_ascii_digit() { start -= 1; }
                if start > 0 && bytes[start - 1] == b'a' { continue; }
                if let Ok(b_val) = key[start..i].parse::<f32>() {
                    if (0.5..=2500.0).contains(&b_val) { max_params_b = Some(max_params_b.map_or(b_val, |prev| prev.max(b_val))); }
                }
            }
        }
        if let Some(p) = max_params_b {
            let size = (p * 0.58 * 10.0).round() / 10.0;
            return (size, ModelBenchmark::calculate_vram(size));
        }
        let has_small_tok = key.contains("mini") && !key.contains("minimax");
        if has_small_tok || key.contains("small") || key.contains("nano") || key.contains("lite") { (8.0, 9.8) }
        else if key.contains("flash") || key.contains("fast") || key.contains("air") { (16.0, 19.2) }
        else { (48.0, 56.0) }
    }

    pub fn into_standalone_models(track_map: &HashMap<String, ArenaTrackScore>, existing_keys: &HashSet<String>) -> Vec<ModelBenchmark> {
        let mut out = Vec::new();
        for (key, tr) in track_map {
            if existing_keys.contains(key) || existing_keys.iter().any(|k| k.len() >= 6 && (k == key || (k.contains(key) && k.len() <= key.len() + 4))) {
                continue;
            }
            let primary = tr.score_image.or(tr.score_video).or(tr.score_text).or(tr.score_search).or(tr.score_vision).or(tr.score_webdev).or(tr.score_agentic);
            let Some(sc) = primary else { continue; };
            let mod_detected = if tr.score_video.is_some() { ModelModality::VideoGen }
            else if tr.score_image.is_some() { ModelModality::ImageGen }
            else { ModelModality::detect(key, &tr.display_name, None, &[]) };

            let mut specialty = DomainSpecialty::detect_with_context(key, &tr.display_name, None, &[], "", None, mod_detected);
            if tr.score_search.is_some() && tr.score_text.is_none() && tr.score_webdev.is_none() && tr.score_image.is_none() && tr.score_video.is_none() {
                specialty = DomainSpecialty::WebSearch;
            }
            let (est_size, est_vram) = if tr.is_proprietary { (0.0, 0.0) } else { Self::estimate_open_weights_gb(key) };
            let is_llm = matches!(mod_detected, ModelModality::Text | ModelModality::Multimodal);
            let provider_name = canonicalize_provider_slug(&tr.org);
            let family = extract_dynamic_family("", &tr.display_name);
            out.push(ModelBenchmark {
                id: format!("arena/{key}"),
                name: tr.display_name.clone(),
                family,
                size_gb: est_size,
                vram_rec_gb: est_vram,
                tps_hardware: Some(if tr.is_proprietary { format!("Arena.ai ({provider_name})") } else { "Arena.ai Verified".into() }),
                scores: BenchmarkScores {
                    open_llm: if is_llm { tr.score_text.or(tr.score_vision) } else { None },
                    coding: if is_llm { tr.score_webdev } else { None },
                    agentic: if is_llm { tr.score_agentic } else { None },
                    math_lvl5: if is_llm { tr.score_math } else { None },
                    real_world: if is_llm { tr.score_search } else { None },
                    image_bench: tr.score_image,
                    video_bench: tr.score_video,
                    average: Some(sc),
                    ..Default::default()
                },
                downloads: 2_500_000,
                likes: 8_000,
                hf_url: "https://arena.ai/leaderboard".into(),
                is_moe: false,
                context_k: 128,
                is_cloud: tr.is_proprietary,
                provider: if tr.is_proprietary { Some(provider_name) } else { None },
                release_year: tr.year,
                modality: mod_detected,
                specialty,
                ..Default::default()
            });
        }
        out
    }
}
