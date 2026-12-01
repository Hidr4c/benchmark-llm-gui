use std::collections::HashMap;
use async_trait::async_trait;
use crate::domain::economic::EconomicScores;
use crate::domain::modality::ModelModality;
use crate::domain::model::{BenchmarkScores, ModelBenchmark};
use crate::domain::source_leaderboard::{SourceLeaderboard, SourceLeaderboardsData};
use crate::domain::specialty::DomainSpecialty;
use crate::domain::traits::IModelFetcher;
use super::aiiq_adapter::AiiqAdapter;
use super::cloud_adapter::CloudModelAdapter;
use super::code_eval_adapter::CodeEvalAdapter;
use super::comfyui_adapter::ComfyUiAdapter;
use super::economic_adapter::EconomicBenchmarkAdapter;
use super::helpers::{estimate_gguf_size_for_modality, estimate_scores, estimate_tps, extract_release_year, generate_ollama_tag, normalize, parse_model_identity};
use super::hf_adapter::{HfModelItem, HuggingFaceAdapter};
use super::hf_leaderboards_adapter::HfLeaderboardsAdapter;
use super::leaderboard_adapter::{LeaderboardAdapter, LeaderboardRow};
use super::lmarena_adapter::LmArenaAdapter;
use super::media_bench_adapter::MediaBenchAdapter;
use super::music_bio_adapter::MusicBioAdapter;
use super::science_bench_adapter::{integrate_science_specialists, ScienceBenchAdapter};
use super::speed_adapter::{SpeedBenchmarkAdapter, SpeedRecord};
use super::tts_arena_adapter::TtsArenaAdapter;
use super::unifier_external::{integrate_external_leaderboards, refresh_post_merge_specialties};
use super::unifier_media::{integrate_media_and_arenas, register_existing_keys};
use super::vram_benchmark_adapter::{VramBenchmarkAdapter, VramBenchmarkRecord};

pub struct LiveModelFetcher {
    hf_adapter: HuggingFaceAdapter,
    lb_adapter: LeaderboardAdapter,
    speed_adapter: SpeedBenchmarkAdapter,
    vram_bench_adapter: VramBenchmarkAdapter,
    cloud_adapter: CloudModelAdapter,
    economic_adapter: EconomicBenchmarkAdapter,
    comfy_adapter: ComfyUiAdapter,
    lmarena_adapter: LmArenaAdapter,
    media_bench_adapter: MediaBenchAdapter,
    tts_adapter: TtsArenaAdapter,
    aiiq_adapter: AiiqAdapter,
    hf_lb_adapter: HfLeaderboardsAdapter,
    music_bio_adapter: MusicBioAdapter,
    code_eval_adapter: CodeEvalAdapter,
    science_adapter: ScienceBenchAdapter,
}

impl Default for LiveModelFetcher {
    fn default() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) BenchmarkLLM/2.0")
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("Failed to initialize HTTP client");

        Self {
            hf_adapter: HuggingFaceAdapter::new(client.clone()),
            lb_adapter: LeaderboardAdapter::new(client.clone()),
            speed_adapter: SpeedBenchmarkAdapter::new(client.clone()),
            vram_bench_adapter: VramBenchmarkAdapter::new(client.clone()),
            cloud_adapter: CloudModelAdapter::new(client.clone()),
            economic_adapter: EconomicBenchmarkAdapter::new(client.clone()),
            comfy_adapter: ComfyUiAdapter::new(client.clone()),
            lmarena_adapter: LmArenaAdapter::new(client.clone()),
            media_bench_adapter: MediaBenchAdapter::new(client.clone()),
            tts_adapter: TtsArenaAdapter::new(client.clone()),
            aiiq_adapter: AiiqAdapter::new(client.clone()),
            hf_lb_adapter: HfLeaderboardsAdapter::new(client.clone()),
            music_bio_adapter: MusicBioAdapter::new(client.clone()),
            code_eval_adapter: CodeEvalAdapter::new(client.clone()),
            science_adapter: ScienceBenchAdapter::new(client),
        }
    }
}

impl LiveModelFetcher {
    async fn retry_fetch<F, Fut, T>(op: F, src_name: &str) -> Result<T, String>
    where F: Fn() -> Fut, Fut: std::future::Future<Output = Result<T, String>> {
        let mut delay = std::time::Duration::from_millis(600);
        for attempt in 1..=3 {
            match op().await {
                Ok(val) => return Ok(val),
                Err(e) if attempt == 3 => return Err(format!("{src_name} ({e})")),
                Err(_) => { tokio::time::sleep(delay).await; delay *= 2; }
            }
        }
        Err(format!("{src_name} (Max retries)"))
    }

    async fn fetch_internal(&self) -> Result<(Vec<ModelBenchmark>, SourceLeaderboardsData), String> {
        let (core_res, ext_res) = tokio::join!(
            async {
                tokio::join!(
                    Self::retry_fetch(|| self.hf_adapter.fetch_models(), "HuggingFace Hub"),
                    Self::retry_fetch(|| self.lb_adapter.fetch_scores(), "Open LLM Leaderboard"),
                    Self::retry_fetch(|| self.speed_adapter.fetch_speeds(), "LLM-Speed"),
                    Self::retry_fetch(|| self.vram_bench_adapter.fetch_benchmarks(), "VRAM Benchmarks"),
                    Self::retry_fetch(|| self.cloud_adapter.fetch_cloud_models(), "OpenRouter / LiteLLM"),
                    self.economic_adapter.fetch_all(),
                )
            },
            async {
                tokio::join!(
                    self.comfy_adapter.fetch_comfy_models(),
                    self.lmarena_adapter.fetch_all_tracks_with_boards(),
                    self.media_bench_adapter.fetch_all_with_boards(),
                    self.tts_adapter.fetch_tts_with_board(),
                    self.aiiq_adapter.fetch_all_with_boards(),
                    self.hf_lb_adapter.fetch_all_with_boards(),
                    self.music_bio_adapter.fetch_all_with_boards(),
                    self.code_eval_adapter.fetch_all(),
                    self.science_adapter.fetch_all_with_boards(),
                )
            },
        );

        let (hf_res, lb_res, speed_res, vram_res, cloud_res, econ_map) = core_res;
        let (comfy_res, (arena_map, arena_b), (media_map, media_b), (tts_map, tts_b),
             (aiiq_map, aiiq_b), (hf_lb_map, hf_b), (music_map, bio_map, mb_b), (ce_map, ce_b), (sci_entries, sci_b)) = ext_res;

        let mut hf_models = hf_res?;
        hf_models.sort_by(|a, b| b.downloads.cmp(&a.downloads));
        let (lb_map, speed_map, vram_map) = (lb_res.unwrap_or_default(), speed_res.unwrap_or_default(), vram_res.unwrap_or_default());

        let mut unified = Self::unify_models(hf_models, &lb_map, &speed_map, &vram_map, &econ_map);
        if let Ok(mut cloud_models) = cloud_res {
            for m in &mut cloud_models {
                let norm = normalize(&m.name);
                if let Some(eb) = econ_map.get(&norm).or_else(|| econ_map.iter().find_map(|(k, v)| if k.len() >= 5 && norm.contains(k) { Some(v) } else { None })) {
                    m.economic = Some(eb.clone());
                    if let Some(cs) = eb.composite_score() { m.scores.real_world = Some(cs); }
                }
            }
            unified.extend(cloud_models);
        }

        integrate_media_and_arenas(&mut unified, &arena_map, &tts_map, &media_map, comfy_res.unwrap_or_default());
        let mut existing_keys = register_existing_keys(&unified);
        integrate_external_leaderboards(&mut unified, &aiiq_map, &hf_lb_map, &music_map, &bio_map, &ce_map, &mut existing_keys);
        integrate_science_specialists(&mut unified, &sci_entries, &mut existing_keys);
        refresh_post_merge_specialties(&mut unified);

        let mut boards: Vec<SourceLeaderboard> = Vec::new();
        for group in [arena_b, ce_b, hf_b, aiiq_b, mb_b, media_b, sci_b] { boards.extend(group); }
        if let Some(tb) = tts_b { boards.push(tb); }
        boards.sort_by(|a, b| a.category.cmp(&b.category).then_with(|| a.source_name.cmp(&b.source_name)));
        Ok((unified, SourceLeaderboardsData { leaderboards: boards }))
    }
}

#[async_trait]
impl IModelFetcher for LiveModelFetcher {
    async fn fetch_and_unify(&self) -> Result<Vec<ModelBenchmark>, String> {
        self.fetch_internal().await.map(|(models, _)| models)
    }

    async fn fetch_and_unify_with_sources(&self) -> Result<(Vec<ModelBenchmark>, SourceLeaderboardsData), String> {
        self.fetch_internal().await
    }
}

impl LiveModelFetcher {
    fn unify_models(
        hf_models: Vec<HfModelItem>,
        leaderboard: &HashMap<String, LeaderboardRow>,
        speeds: &HashMap<String, SpeedRecord>,
        vram_bench: &HashMap<String, VramBenchmarkRecord>,
        econ_bench: &HashMap<String, EconomicScores>,
    ) -> Vec<ModelBenchmark> {
        let mut known_params: HashMap<String, f32> = HashMap::new();
        for hf in &hf_models {
            let (name, _, name_p) = parse_model_identity(&hf.id);
            if let Some(p) = name_p.or_else(|| hf.safetensors_params_b()) {
                let k = normalize(&name);
                if k.len() >= 4 {
                    known_params.entry(k).or_insert(p);
                }
            }
        }

        let mut name_counts: HashMap<String, u8> = HashMap::new();
        let mut results = Vec::new();
        for hf in hf_models {
            let (name, family, parsed_params_b) = parse_model_identity(&hf.id);
            let norm_id = normalize(&hf.id);
            let norm_name = normalize(&name);
            // Keep top 2 distinct community mirrors per identical base model name to prevent clone flooding
            let seen_c = name_counts.entry(norm_name.clone()).or_insert(0);
            if *seen_c >= 2 { continue; }
            *seen_c += 1;

            let params_b = parsed_params_b.or_else(|| hf.safetensors_params_b()).or_else(|| known_params.get(&norm_name).copied());
            let modality = ModelModality::detect(&hf.id, &name, hf.pipeline_tag.as_deref(), &hf.tags);
            let is_embedding = modality == ModelModality::Embedding;

            let lb_match = if is_embedding || !matches!(modality, ModelModality::Text | ModelModality::Multimodal) {
                None
            } else {
                leaderboard.get(&norm_id).or_else(|| leaderboard.get(&norm_name))
            };

            let vram_match = vram_bench.get(&norm_id).or_else(|| vram_bench.get(&norm_name)).or_else(|| {
                params_b.and_then(|p| {
                    let fam = family.to_lowercase();
                    let p_tag = format!("{:.0}b", p);
                    vram_bench.iter().find_map(|(k, v)| {
                        if k.contains(&fam) {
                            if let Some(idx) = k.find(&p_tag) {
                                if idx == 0 || !k.as_bytes()[idx - 1].is_ascii_digit() { return Some(v); }
                            }
                        }
                        None
                    })
                })
            });

            let is_llm_mod = matches!(modality, ModelModality::Text | ModelModality::Multimodal);
            let (mut scores, lb_params, lb_moe) = if let Some(lb) = lb_match {
                let cal_avg = lb.average.map(|v| ModelBenchmark::calibrate_score(v as f32, "open_llm"));
                (BenchmarkScores {
                    open_llm: cal_avg, average: cal_avg,
                    ifeval: lb.ifeval.map(|v| v as f32), bbh: lb.bbh.map(|v| v as f32),
                    math_lvl5: lb.math.map(|v| ModelBenchmark::calibrate_score(v as f32, "math")),
                    gpqa: lb.gpqa.map(|v| ModelBenchmark::calibrate_score(v as f32, "gpqa")),
                    mmlu_pro: lb.mmlu_pro.map(|v| ModelBenchmark::calibrate_score(v as f32, "open_llm")),
                    musr: lb.musr.map(|v| v as f32), ..Default::default()
                }, lb.params_b.map(|p| p as f32), lb.moe.unwrap_or(false))
            } else if is_llm_mod {
                // Put smooth prior strictly in `average` (never fake measured `open_llm`)
                let fallback = estimate_scores(&name, params_b);
                (BenchmarkScores { average: fallback.average, ..Default::default() }, None, false)
            } else {
                (BenchmarkScores::default(), None, false)
            };

            if is_llm_mod {
                if let Some(vb) = vram_match {
                    if let Some(c) = vb.coding { scores.coding = Some(c); }
                    if let Some(a) = vb.agentic { scores.agentic = Some(a); }
                    if scores.open_llm.is_none() { scores.open_llm = vb.quality; }
                }
            }

            let econ_match = if is_llm_mod {
                econ_bench.get(&norm_id).or_else(|| econ_bench.get(&norm_name)).or_else(|| {
                    econ_bench.iter().find_map(|(k, v)| if k.len() >= 5 && (norm_id.contains(k) || norm_name.contains(k)) { Some(v) } else { None })
                })
            } else { None };
            if let Some(eb) = econ_match {
                if let Some(cs) = eb.composite_score() { scores.real_world = Some(cs); }
            }

            let final_params = params_b.or(lb_params);
            let size_gb = estimate_gguf_size_for_modality(final_params, &name, modality);
            let vram_rec_gb = ModelBenchmark::calculate_vram(size_gb);
            let param_tag = final_params.map(|p| if p >= 1.0 { format!("{:.0}b", p.round()) } else { format!("{:.1}b", p) });

            let speed_match = speeds.get(&norm_id).or_else(|| speeds.get(&norm_name)).or_else(|| {
                param_tag.as_ref().and_then(|ptag| {
                    speeds.iter().find_map(|(k, v)| if k.contains(&family.to_lowercase()) && k.contains(ptag) { Some(v) } else { None })
                })
            });
            let physically_valid_speed = speed_match.and_then(|s| {
                let is_24gb = s.accelerator.contains("4090") || s.accelerator.contains("24GB") || s.accelerator.contains("3090");
                if (is_24gb && vram_rec_gb > 24.5) || (s.accelerator.contains("16GB") && vram_rec_gb > 16.5)
                    || (s.accelerator.contains("8GB") && vram_rec_gb > 8.5)
                    || (final_params.unwrap_or(0.0) >= 25.0 && s.tps > 75.0) {
                    None
                } else { Some(s) }
            });

            let (tps, tps_hw) = match (physically_valid_speed, vram_match) {
                (Some(s), _) => (Some(s.tps), Some(s.accelerator.clone())),
                (None, Some(vb)) if vb.tok_s.is_some() && vram_rec_gb <= 24.5 && (vram_rec_gb < 16.0 || vb.tok_s.unwrap_or(0.0) <= 65.0) => {
                    (vb.tok_s, Some("GPU Unified".into()))
                }
                _ => estimate_tps(final_params),
            };
            let is_moe = lb_moe || name.to_lowercase().contains("moe") || name.to_lowercase().contains("a3b")
                || hf.tags.iter().any(|t| t == "moe" || t == "mixture-of-experts");
            let release_year = extract_release_year(&hf.id, &name, hf.created_at.as_deref());
            let specialty = DomainSpecialty::detect_with_context(&hf.id, &name, hf.pipeline_tag.as_deref(), &hf.tags, "", Some(&scores), modality);

            results.push(ModelBenchmark {
                id: hf.id.clone(), name, family: family.clone(), param_count_b: final_params, size_gb, vram_rec_gb,
                tokens_per_sec: tps, tps_hardware: tps_hw, scores, downloads: hf.downloads, likes: hf.likes,
                ollama_tag: generate_ollama_tag(&family, final_params), hf_url: format!("https://huggingface.co/{}", hf.id),
                is_moe, context_k: 32, is_cloud: false, release_year, modality, specialty, economic: econ_match.cloned(),
                ..Default::default()
            });
        }
        results
    }
}
